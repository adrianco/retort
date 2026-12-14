// The hot path: observe / tick / flush (SPEC.md §4–§8; ADR 2, 5, 6, 7).
//
// Native Go port of plausibility-core/src/hotpath.rs. This is a line-by-line
// port: the check order (§4.0), the integer arithmetic (ADR 5), the spike
// ladder (ADR 6) and the fail-open behaviour (ADR 7) are identical, so the
// golden corpus (ADR 4) binds the two implementations together.
//
// observe is a pure state machine: no I/O. Per-series state lives in a
// pre-allocated bounded table; deferred run and summary records are stashed
// in a single pending slot the caller drains with TakePending.

package core

import "math"

// Sample is one input sample (SPEC.md §2.1).
type Sample struct {
	SeriesID      uint64
	EventTimeNs   int64
	ArrivalTimeNs int64
	Value         float64
	HasSeq        bool
	Seq           uint64
}

// Observed is the result of Observe: a verdict for every sample, plus whether
// an individual sample record should be emitted (SPEC.md §8).
type Observed struct {
	Verdict Verdict
	Emit    bool
}

// Counters are the filter heartbeat counters (SPEC.md §6.4; ADR 7).
type Counters struct {
	SamplesObserved         uint64
	OverCapSamples          uint64
	PendingOverflow         uint64
	RecordsSample           uint64
	RecordsRun              uint64
	RecordsSummary          uint64
	RecordsMissing          uint64
	SamplesDroppedBySampler uint64
	GlobalWindowCount       uint64
}

// Filter is the plausibility hot-path filter.
type Filter struct {
	Table             *ThresholdTable
	Series            *SeriesTable
	GlobalWindowIndex int64
	GlobalWindowCount uint64
	HasPending        bool
	Pending           Record
	Metrics           Counters
}

// NewFilter constructs a filter with the given threshold table and
// cardinality cap.
func NewFilter(table *ThresholdTable, maxSeries int) *Filter {
	return &Filter{
		Table:             table,
		Series:            NewSeriesTable(maxSeries),
		GlobalWindowIndex: NoTime,
		GlobalWindowCount: 0,
	}
}

// SetTable swaps the threshold table (cold-path publication; SPEC.md §7.1).
func (f *Filter) SetTable(table *ThresholdTable) {
	f.Table = table
}

// TakePending drains the deferred run/summary record produced by the last
// Observe. ok is false when the slot is empty.
func (f *Filter) TakePending() (Record, bool) {
	if !f.HasPending {
		return Record{}, false
	}
	f.HasPending = false
	return f.Pending, true
}

// setPending stores a deferred record, counting (not silently dropping) a
// replacement if the slot is still occupied (SPEC.md §5.7).
func (f *Filter) setPending(record Record) {
	if f.HasPending {
		f.Metrics.PendingOverflow++
	}
	switch record.Kind {
	case RecordRun:
		f.Metrics.RecordsRun++
	case RecordSummary:
		f.Metrics.RecordsSummary++
	}
	f.Pending = record
	f.HasPending = true
}

// Observe processes one sample. It never blocks and never allocates per
// sample on the state-machine path (invariants 2 and 3, SPEC.md §13).
func (f *Filter) Observe(s *Sample) Observed {
	f.Metrics.SamplesObserved++

	// --- resolve effective config (values copied; no table borrow survives) ---
	t := f.Table
	version := t.Version
	windowNs := t.WindowNs
	budget := t.Budget
	globalBudget := t.GlobalBudget
	sampleKeep := t.SampleKeep
	missingFactor := t.MissingFactor
	infrequentFactor := t.InfrequentFactor
	coldValid := t.ColdValid
	eff := t.Effective(s.SeriesID)

	// --- lookup / insert (bounded, SPEC.md §6.2, §6.3) ---
	initEwma := asI64(eff.ExpectedIntervalNs)
	lk := f.Series.GetOrInsert(s.SeriesID, initEwma)
	if lk.Kind == LookupRejected {
		// Over-cap: pass through UNCHECKED (ADR 7). Still emits.
		f.Metrics.OverCapSamples++
		f.Metrics.RecordsSample++
		_, lagMs := lagParts(s.ArrivalTimeNs, s.EventTimeNs)
		flags := FlagUnchecked
		return Observed{
			Verdict: NewVerdict(flags, ActionRung0(flags), 0, lagMs, RungPass, version),
			Emit:    true,
		}
	}
	idx := lk.Index

	state := &f.Series.Slots[idx].State
	wns := asI64(windowNs)
	widx := divEuclid(s.ArrivalTimeNs, wns)

	// --- window rollover (SPEC.md §5.2) ---
	var deferred *Record
	firstSight := !state.Initialised
	if firstSight {
		state.Initialised = true
		state.WindowIndex = widx
		state.WindowCount = 0
		state.Rung = RungPass
	} else if widx != state.WindowIndex {
		// flush any open structure from the previous window
		if state.OpenRun != nil {
			run := *state.OpenRun
			state.OpenRun = nil
			r := buildRunRecord(s.SeriesID, &run, version)
			deferred = &r
		} else if state.OpenSummary != nil {
			sum := *state.OpenSummary
			state.OpenSummary = nil
			r := buildSummaryRecord(s.SeriesID, &sum, version)
			deferred = &r
		}
		// de-escalate at most one rung per window
		state.Rung = satSubU8(state.Rung, 1)
		state.WindowIndex = widx
		state.WindowCount = 0
	}

	// --- global window rollover + counts (SPEC.md §4.8) ---
	if widx != f.GlobalWindowIndex {
		f.GlobalWindowIndex = widx
		f.GlobalWindowCount = 0
	}
	state.WindowCount = satAddU32(state.WindowCount, 1)
	f.GlobalWindowCount = satAddU(f.GlobalWindowCount, 1)
	f.Metrics.GlobalWindowCount = f.GlobalWindowCount
	c := state.WindowCount

	// --- rung target + immediate escalation (SPEC.md §5.1) ---
	target := rungTarget(c, budget)
	if target > state.Rung {
		// flush the open structure belonging to the lower rung
		if state.OpenRun != nil {
			run := *state.OpenRun
			state.OpenRun = nil
			r := buildRunRecord(s.SeriesID, &run, version)
			deferred = &r
		} else if state.OpenSummary != nil {
			sum := *state.OpenSummary
			state.OpenSummary = nil
			r := buildSummaryRecord(s.SeriesID, &sum, version)
			deferred = &r
		}
		state.Rung = target
	}

	// --- per-sample hazard checks (SPEC.md §4.0, fixed order) ---
	prevArrival := state.LastArrivalNs
	hasInterval := prevArrival != NoTime
	var iv int64
	if hasInterval {
		iv = s.ArrivalTimeNs - prevArrival // wrapping, as in Rust
	}
	lagNs, lagMs := lagParts(s.ArrivalTimeNs, s.EventTimeNs)
	value := s.Value
	finite := !math.IsNaN(value) && !math.IsInf(value, 0)

	var flags uint16
	// 1. value class
	if !finite {
		flags |= FlagCorrupted
	}
	if finite {
		// 2. bounds
		if value < eff.Min || value > eff.Max {
			flags |= FlagOverflowed
		}
		// 3. sign
		if (eff.Sign == 1 && value < 0) || (eff.Sign == -1 && value > 0) {
			flags |= FlagOverflowed
		}
		// 4. monotonic counter reset
		if eff.Monotonic && state.HasValue && value < state.LastValue {
			flags |= FlagOverflowed
		}
		// 5. max_step (the allowed subtraction, SPEC.md §2.3)
		if eff.MaxStep != nil {
			if state.HasValue {
				step := value - state.LastValue
				astep := step
				if step < 0 {
					astep = -step
				}
				if astep > *eff.MaxStep {
					flags |= FlagCorrupted
				}
			}
		}
	}
	// 6. out of order
	if s.HasSeq {
		if state.SeqSeen && s.Seq <= state.LastSeq {
			flags |= FlagOutOfOrder
		}
	}
	if state.LastEventTimeNs != NoTime && s.EventTimeNs < state.LastEventTimeNs {
		flags |= FlagOutOfOrder
	}
	// 7. delayed (inclusive budget, SPEC.md §4.10)
	if lagNs >= 0 && lagNs >= asI64(eff.LagBudgetNs) {
		flags |= FlagDelayed
	}
	// 8. too rapid (windowed counts, ADR 6)
	if c > budget {
		flags |= FlagTooRapid
	}
	if f.GlobalWindowCount > uint64(globalBudget) {
		flags |= FlagTooRapid
	}
	// 9. too infrequent (interval vs EWMA rate estimate)
	if hasInterval && iv >= 0 {
		thresh := satMulI(state.IntervalEwmaNs, int64(infrequentFactor))
		if iv > thresh {
			flags |= FlagTooInfrequent
		}
	}

	// --- cold flags / UNCHECKED (SPEC.md §7.3, §7.4) ---
	coldOK := coldValid && eff.HasEntry && s.ArrivalTimeNs < eff.ColdValidUntilNs
	if coldOK {
		flags |= eff.ColdFlags
	} else {
		flags |= FlagUnchecked
	}

	// --- verdict (SPEC.md §3) ---
	rung := state.Rung
	var action uint8
	if rung == RungPass {
		action = ActionRung0(flags)
	} else {
		action = ActionRung(rung)
	}

	// --- state updates (after all checks, SPEC.md §4.0) ---
	if s.HasSeq {
		if !state.SeqSeen {
			state.SeqSeen = true
			state.LastSeq = s.Seq
		} else if s.Seq > state.LastSeq {
			state.LastSeq = s.Seq
		}
	}
	if state.LastEventTimeNs == NoTime || s.EventTimeNs > state.LastEventTimeNs {
		state.LastEventTimeNs = s.EventTimeNs
	}
	if prevArrival == NoTime || s.ArrivalTimeNs > prevArrival {
		state.LastArrivalNs = s.ArrivalTimeNs
	}
	if finite {
		state.HasValue = true
		state.LastValue = value
	}
	// interval EWMA update (power-of-two shift, floor division, SPEC.md §4.9)
	if hasInterval && iv >= 0 {
		delta := (iv - state.IntervalEwmaNs) >> 3
		state.IntervalEwmaNs += delta // wrapping, as in Rust
		if state.IntervalEwmaNs < 1 {
			state.IntervalEwmaNs = 1
		}
	}
	// staleness deadline (SPEC.md §4.1)
	missingPeriod := satMulI(asI64(eff.ExpectedIntervalNs), int64(missingFactor))
	state.DeadlineNs = satAddI(state.LastEventTimeNs, missingPeriod)

	// --- rung behaviour (SPEC.md §5.3–§5.6) ---
	var emit bool
	suppressed := uint32(0)
	switch rung {
	case RungPass:
		emit = true
		f.Metrics.RecordsSample++
	case RungDedup:
		vbits := math.Float64bits(value)
		if state.OpenRun != nil && state.OpenRun.ValueBits == vbits {
			r := state.OpenRun
			r.Count = satAddU32(r.Count, 1)
			r.LastEventNs = s.EventTimeNs
			r.LastArrivalNs = s.ArrivalTimeNs
			r.Flags |= flags
			r.LastLagMs = lagMs
		}
		if state.OpenRun == nil || state.OpenRun.ValueBits != vbits {
			// close any existing run (value changed), then open a new one
			if state.OpenRun != nil {
				old := *state.OpenRun
				state.OpenRun = nil
				if deferred == nil {
					r := buildRunRecord(s.SeriesID, &old, version)
					deferred = &r
				}
			}
			state.OpenRun = &RunState{
				ValueBits:      vbits,
				Count:          1,
				FirstEventNs:   s.EventTimeNs,
				LastEventNs:    s.EventTimeNs,
				FirstArrivalNs: s.ArrivalTimeNs,
				LastArrivalNs:  s.ArrivalTimeNs,
				Flags:          flags,
				LastLagMs:      lagMs,
			}
		}
		emit = false
	case RungSummarise:
		if state.OpenSummary == nil {
			wstart := satMulI(state.WindowIndex, wns)
			wend := satAddI(wstart, wns)
			st := NewSummaryState(wstart, wend)
			state.OpenSummary = &st
		}
		sum := state.OpenSummary
		sum.Count = satAddU32(sum.Count, 1)
		if finite {
			sum.Sum += value
			if value < sum.Min {
				sum.Min = value
			}
			if value > sum.Max {
				sum.Max = value
			}
			sum.Last = value
			if b, ok := SketchBucket(value); ok {
				sum.Sketch[b] = satAddU32(sum.Sketch[b], 1)
			}
		}
		if sum.FirstArrivalNs == NoTime {
			sum.FirstArrivalNs = s.ArrivalTimeNs
		}
		sum.LastArrivalNs = s.ArrivalTimeNs
		sum.Flags |= flags
		sum.LastLagMs = lagMs
		emit = false
	default:
		// RungSample
		keepMod := uint64(maxU32(sampleKeep, 1))
		state.SampleCounter++ // wrapping, as in Rust
		keep := state.SampleCounter%keepMod == 0
		if keep {
			suppressed = state.PendingSuppressed
			state.PendingSuppressed = 0
			emit = true
			f.Metrics.RecordsSample++
		} else {
			state.PendingSuppressed = satAddU32(state.PendingSuppressed, 1)
			f.Metrics.SamplesDroppedBySampler++
			emit = false
		}
	}

	verdict := NewVerdict(flags, action, suppressed, lagMs, rung, version)

	// --- publish the deferred record (at most one per observe) ---
	if deferred != nil {
		f.setPending(*deferred)
	}

	return Observed{Verdict: verdict, Emit: emit}
}

// Tick fires staleness deadlines (SPEC.md §4.1). Returns missing records in
// ascending slot order.
func (f *Filter) Tick(nowNs int64) []Record {
	var out []Record
	coldValid := f.Table.ColdValid
	version := f.Table.Version
	for i := range f.Series.Slots {
		if f.Series.Slots[i].Occupied {
			seriesID := f.Series.Slots[i].SeriesID
			deadline := f.Series.Slots[i].State.DeadlineNs
			if deadline != NoTime && nowNs >= deadline {
				eff := f.Table.Effective(seriesID)
				coldOK := coldValid && eff.HasEntry && nowNs < eff.ColdValidUntilNs
				flags := FlagMissing
				if !coldOK {
					flags |= FlagUnchecked
				}
				rung := f.Series.Slots[i].State.Rung
				out = append(out, buildMissingRecord(seriesID, deadline, flags, rung, version))
				f.Metrics.RecordsMissing++
				// re-arm: at most one firing per tick call
				missingPeriod := satMulI(asI64(eff.ExpectedIntervalNs), int64(f.Table.MissingFactor))
				f.Series.Slots[i].State.DeadlineNs = satAddI(deadline, missingPeriod)
			}
		}
	}
	return out
}

// Flush drains all open runs and summaries in ascending slot order
// (SPEC.md §5.8).
func (f *Filter) Flush() []Record {
	var out []Record
	version := f.Table.Version
	for i := range f.Series.Slots {
		if f.Series.Slots[i].Occupied {
			seriesID := f.Series.Slots[i].SeriesID
			if f.Series.Slots[i].State.OpenSummary != nil {
				sum := *f.Series.Slots[i].State.OpenSummary
				f.Series.Slots[i].State.OpenSummary = nil
				out = append(out, buildSummaryRecord(seriesID, &sum, version))
				f.Metrics.RecordsSummary++
			}
			if f.Series.Slots[i].State.OpenRun != nil {
				run := *f.Series.Slots[i].State.OpenRun
				f.Series.Slots[i].State.OpenRun = nil
				out = append(out, buildRunRecord(seriesID, &run, version))
				f.Metrics.RecordsRun++
			}
		}
	}
	return out
}

// ---------------------------------------------------------------------------
// helpers
// ---------------------------------------------------------------------------

// lagParts splits arrival/event times into (lag_ns, lag_ms) per SPEC.md §3.4.
func lagParts(arrivalNs, eventNs int64) (int64, uint32) {
	lagNs := satSubI(arrivalNs, eventNs)
	if lagNs < 0 {
		return lagNs, 0
	}
	clamped := lagNs
	if clamped > math.MaxUint32 {
		clamped = math.MaxUint32
	}
	return lagNs, uint32(clamped / 1_000_000)
}

// rungTarget is the rung target for a windowed arrival count (SPEC.md §5.1).
func rungTarget(count uint32, budget uint32) uint8 {
	c := uint64(count)
	b := uint64(budget)
	if c <= b {
		return RungPass
	}
	if c <= satMulU(b, 4) {
		return RungDedup
	}
	if c <= satMulU(b, 16) {
		return RungSummarise
	}
	return RungSample
}

func buildRunRecord(seriesID uint64, run *RunState, thresholdVersion uint16) Record {
	flags := run.Flags | FlagSummarised
	verdict := NewVerdict(
		flags,
		ActionDedup,
		satSubU32(run.Count, 1),
		run.LastLagMs,
		RungDedup,
		thresholdVersion,
	)
	return Record{
		Kind:     RecordRun,
		SeriesID: seriesID,
		Verdict:  verdict,
		Payload: Payload{
			Kind:           RecordRun,
			Value:          math.Float64frombits(run.ValueBits),
			Count:          run.Count,
			FirstEventNs:   run.FirstEventNs,
			LastEventNs:    run.LastEventNs,
			FirstArrivalNs: run.FirstArrivalNs,
			LastArrivalNs:  run.LastArrivalNs,
		},
	}
}

func buildSummaryRecord(seriesID uint64, sum *SummaryState, thresholdVersion uint16) Record {
	flags := sum.Flags | FlagSummarised
	verdict := NewVerdict(
		flags,
		ActionSummarise,
		satSubU32(sum.Count, 1),
		sum.LastLagMs,
		RungSummarise,
		thresholdVersion,
	)
	return Record{
		Kind:     RecordSummary,
		SeriesID: seriesID,
		Verdict:  verdict,
		Payload: Payload{
			Kind:           RecordSummary,
			Count:          sum.Count,
			Sum:            sum.Sum,
			Min:            sum.Min,
			Max:            sum.Max,
			Last:           sum.Last,
			WindowStartNs:  sum.WindowStartNs,
			WindowEndNs:    sum.WindowEndNs,
			FirstArrivalNs: sum.FirstArrivalNs,
			LastArrivalNs:  sum.LastArrivalNs,
			Sketch:         sum.Sketch,
		},
	}
}

func buildMissingRecord(seriesID uint64, deadlineNs int64, flags uint16, rung uint8, thresholdVersion uint16) Record {
	verdict := NewVerdict(flags, ActionAnnotate, 0, 0, rung, thresholdVersion)
	return Record{
		Kind:     RecordMissing,
		SeriesID: seriesID,
		Verdict:  verdict,
		Payload:  Payload{Kind: RecordMissing, DeadlineNs: deadlineNs},
	}
}
