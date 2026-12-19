package core

import (
	"math"
	"slices"
)

// Kind is what a record stands for (SPEC 7).
type Kind uint8

const (
	KindSample Kind = iota
	KindRun
	KindSummary
	KindMissing
)

// String is the JSON Lines kind name.
func (k Kind) String() string {
	switch k {
	case KindSample:
		return "sample"
	case KindRun:
		return "run"
	case KindSummary:
		return "summary"
	case KindMissing:
		return "missing"
	}
	return "unknown"
}

// Record is one output record. Plain data.
type Record struct {
	Kind     Kind
	Series   uint64
	SeqFirst uint64
	SeqLast  uint64
	TFirstNs int64
	TLastNs  int64
	Value    float64
	Min      float64
	Max      float64
	Sum      float64
	Verdict  Verdict
	// Sketch is set for runs and summaries only (SPEC 5.6).
	Sketch Sketch
}

// Sample is one input sample.
type Sample struct {
	Series    uint64
	Seq       uint64
	EventNs   int64
	ArrivalNs int64
	Value     float64
}

// Sink receives records in processing order.
type Sink interface {
	Emit(Record)
}

// SliceSink collects records in a slice.
type SliceSink []Record

// Emit appends the record.
func (s *SliceSink) Emit(r Record) { *s = append(*s, r) }

// Stats are the filter's own counters (ADR 7).
type Stats struct {
	Samples             uint64
	PassthroughOverflow uint64
	TablesInstalled     uint64
	TablesRejected      uint64
}

type snap struct {
	value   float64
	seq     uint64
	event   int64
	arrival int64
}

type aggKind uint8

const (
	aggNone aggKind = iota
	aggRun
	aggSummary
)

// agg is a held run (rung 1) or summary (rung 2). The zero value is none.
type agg struct {
	kind     aggKind
	window   int64
	count    uint64
	first    snap
	last     snap
	min      float64
	max      float64
	sum      float64
	flags    uint16
	maxLagNs int64
	sketch   Sketch
}

type state struct {
	id          uint64
	live        bool
	deadline    int64
	missing     bool
	hasLast     bool
	lastSeq     uint64
	lastEvent   int64
	hasArrival  bool
	lastArrival int64
	hasValue    bool
	lastValue   float64
	lastSnap    snap
	winInit     bool
	win         int64
	winCount    uint64
	rung        uint8
	sampleIdx   uint64
	agg         agg
	carryCount  uint64
	carryFlags  uint16
	carry       snap
}

func freshState(id uint64) state {
	return state{id: id, deadline: math.MaxInt64}
}

// target is the ladder rung for a window count (ADR 6).
func target(count, budget uint64) uint8 {
	switch {
	case count <= budget:
		return 0
	case count <= satMulU64(budget, 4):
		return 1
	case count <= satMulU64(budget, 16):
		return 2
	}
	return 3
}

func satMulU64(a, b uint64) uint64 {
	if a != 0 && b > math.MaxUint64/a {
		return math.MaxUint64
	}
	return a * b
}

func lagMs(ns int64) uint32 {
	if ns <= 0 {
		return 0
	}
	ms := ns / 1_000_000
	if ms > math.MaxUint32 {
		return math.MaxUint32
	}
	return uint32(ms)
}

func makeVerdict(flags uint16, act uint8, suppressed uint64, lagNs int64, rung uint8, version uint16) Verdict {
	if suppressed > math.MaxUint32 {
		suppressed = math.MaxUint32
	}
	return Verdict{
		Confidence:       Confidence(flags),
		Action:           act,
		Flags:            flags,
		Suppressed:       uint32(suppressed),
		LagMs:            lagMs(lagNs),
		FormatVersion:    FormatVersion,
		Rung:             rung,
		ThresholdVersion: version,
	}
}

func annotateAction(flags uint16) uint8 {
	if flags&AnnotateMask != 0 {
		return ActionAnnotate
	}
	return ActionPass
}

// pushSample emits one sample record and absorbs the carry (SPEC 5.5).
func (st *state) pushSample(version uint16, sn snap, flags uint16, act uint8, lagNs int64, out Sink) {
	suppressed := st.carryCount
	f := flags | st.carryFlags
	st.carryCount = 0
	st.carryFlags = 0
	out.Emit(Record{
		Kind:     KindSample,
		Series:   st.id,
		SeqFirst: sn.seq,
		SeqLast:  sn.seq,
		TFirstNs: sn.arrival,
		TLastNs:  sn.arrival,
		Value:    sn.value,
		Min:      sn.value,
		Max:      sn.value,
		Sum:      sn.value,
		Verdict:  makeVerdict(f, act, suppressed, lagNs, st.rung, version),
	})
}

// flushAgg emits the pending aggregate of a series, if any (SPEC 5.3).
func (st *state) flushAgg(version uint16, out Sink) {
	if st.agg.kind == aggNone {
		return
	}
	a := st.agg
	st.agg = agg{}
	if a.count == 1 {
		st.pushSample(version, a.first, a.flags, annotateAction(a.flags), a.maxLagNs, out)
		return
	}
	kind, act := KindRun, ActionDedup
	if a.kind == aggSummary {
		kind, act = KindSummary, ActionSummarise
	}
	suppressed := satAddU64(a.count-1, st.carryCount)
	f := a.flags | FlagSummarised | st.carryFlags
	st.carryCount = 0
	st.carryFlags = 0
	out.Emit(Record{
		Kind:     kind,
		Series:   st.id,
		SeqFirst: a.first.seq,
		SeqLast:  a.last.seq,
		TFirstNs: a.first.arrival,
		TLastNs:  a.last.arrival,
		Value:    a.last.value,
		Min:      a.min,
		Max:      a.max,
		Sum:      a.sum,
		Verdict:  makeVerdict(f, act, suppressed, a.maxLagNs, st.rung, version),
		Sketch:   a.sketch,
	})
}

// flushCarry emits the carry as a sample record when no record will absorb it.
func (st *state) flushCarry(version uint16, out Sink) {
	if st.carryCount == 0 {
		return
	}
	c := st.carryCount
	f := st.carryFlags
	sn := st.carry
	st.carryCount = 0
	st.carryFlags = 0
	lag := satSub(sn.arrival, sn.event)
	out.Emit(Record{
		Kind:     KindSample,
		Series:   st.id,
		SeqFirst: sn.seq,
		SeqLast:  sn.seq,
		TFirstNs: sn.arrival,
		TLastNs:  sn.arrival,
		Value:    sn.value,
		Min:      sn.value,
		Max:      sn.value,
		Sum:      sn.value,
		Verdict:  makeVerdict(f, ActionSample, c-1, lag, st.rung, version),
	})
}

func (a *agg) start(kind aggKind, window int64, sn snap, flags uint16, lagNs int64) {
	*a = agg{
		kind:     kind,
		window:   window,
		count:    1,
		first:    sn,
		last:     sn,
		min:      sn.value,
		max:      sn.value,
		sum:      sn.value,
		flags:    flags,
		maxLagNs: lagNs,
	}
	a.sketch.Insert(sn.value)
}

func (a *agg) add(sn snap, flags uint16, lagNs int64) {
	a.count++
	a.last = sn
	a.min = rustMin(a.min, sn.value)
	a.max = rustMax(a.max, sn.value)
	a.sum += sn.value
	a.flags |= flags
	a.maxLagNs = max(a.maxLagNs, lagNs)
	a.sketch.Insert(sn.value)
}

// rustMin and rustMax are f64::min and f64::max: a NaN operand yields the other. Aggregated
// values are always finite (SPEC 5.3), so only the zero tie-break is observable.
func rustMin(a, b float64) float64 {
	if math.IsNaN(a) {
		return b
	}
	if math.IsNaN(b) {
		return a
	}
	return math.Min(a, b)
}

func rustMax(a, b float64) float64 {
	if math.IsNaN(a) {
		return b
	}
	if math.IsNaN(b) {
		return a
	}
	return math.Max(a, b)
}

// Filter is the plausibility filter. One instance per pipeline. All state is sized at
// construction; Observe allocates nothing once the table is built.
type Filter struct {
	engine      EngineConfig
	table       *Table
	slots       []state
	index       map[uint64]uint32
	free        []uint32
	live        int
	now         int64
	minDeadline int64
	gInit       bool
	gWin        int64
	gCount      uint64
	scratch     []dueEntry
	flushIDs    []idSlot
	stats       Stats
}

type dueEntry struct {
	deadline int64
	id       uint64
	slot     uint32
}

type idSlot struct {
	id   uint64
	slot uint32
}

// NewFilter creates a filter with max_series slots allocated.
func NewFilter(engine EngineConfig) (*Filter, error) {
	if err := engine.Validate(); err != nil {
		return nil, err
	}
	n := engine.MaxSeries
	f := &Filter{
		engine:      engine,
		table:       EmptyTable(),
		slots:       make([]state, n),
		index:       make(map[uint64]uint32, n),
		free:        make([]uint32, n),
		now:         math.MinInt64,
		minDeadline: math.MaxInt64,
		scratch:     make([]dueEntry, 0, n),
		flushIDs:    make([]idSlot, 0, n),
	}
	for i := range f.slots {
		f.slots[i] = freshState(0)
	}
	// The free stack pops the lowest slot first, as the Rust filter does.
	for i := range f.free {
		f.free[i] = uint32(n - 1 - i)
	}
	return f, nil
}

// InstallTable validates and installs a table. A rejected table leaves the previous one in force.
func (f *Filter) InstallTable(spec TableSpec) error {
	t, err := BuildTable(spec)
	if err != nil {
		f.stats.TablesRejected++
		return err
	}
	f.table = t
	f.stats.TablesInstalled++
	return nil
}

// Stats returns the filter counters.
func (f *Filter) Stats() Stats { return f.stats }

// LiveSeries is the number of state slots in use.
func (f *Filter) LiveSeries() int { return f.live }

// NowNs is stream time: the largest arrival or tick seen.
func (f *Filter) NowNs() int64 { return f.now }

// TableVersion is the version of the table in force.
func (f *Filter) TableVersion() uint16 { return f.table.Version }

// Tick advances stream time without a sample, firing staleness deadlines.
func (f *Filter) Tick(nowNs int64, out Sink) { f.advance(nowNs, out) }

// Observe processes one sample (SPEC 5).
func (f *Filter) Observe(s Sample, out Sink) {
	f.advance(s.ArrivalNs, out)
	version := f.table.Version
	r := f.table.Lookup(s.Series)

	// Lazy retire (ADR 20, item 3).
	if r.Eff != s.Series {
		if slot, ok := f.index[s.Series]; ok {
			f.retireSlot(slot, out)
		}
	}

	slot, ok := f.slotFor(r.Eff)
	if !ok {
		// Fail open: pass the sample unchecked, count it, keep no state (ADR 7).
		f.stats.PassthroughOverflow++
		out.Emit(Record{
			Kind:     KindSample,
			Series:   s.Series,
			SeqFirst: s.Seq,
			SeqLast:  s.Seq,
			TFirstNs: s.ArrivalNs,
			TLastNs:  s.ArrivalNs,
			Value:    s.Value,
			Min:      s.Value,
			Max:      s.Value,
			Sum:      s.Value,
			Verdict: makeVerdict(FlagUnchecked, ActionPass, 0,
				satSub(s.ArrivalNs, s.EventNs), 0, version),
		})
		return
	}
	f.stats.Samples++

	cfg := f.table.Config(r.Cfg)
	coldValid := f.table.ColdValid(f.now)

	// Global window (SPEC 5.3).
	gwin := divEuclid(s.ArrivalNs, f.engine.WindowNs)
	if !f.gInit {
		f.gInit = true
		f.gWin = gwin
	}
	if gwin > f.gWin {
		f.gWin = gwin
		f.gCount = 0
	}
	f.gCount++
	globalHot := f.gCount > uint64(f.engine.GlobalBudget)

	st := &f.slots[slot]
	finite := !math.IsNaN(s.Value) && !math.IsInf(s.Value, 0)
	lagNs := satSub(s.ArrivalNs, s.EventNs)
	sn := snap{value: s.Value, seq: s.Seq, event: s.EventNs, arrival: s.ArrivalNs}

	// Checks (SPEC 5.2).
	inOrder := !st.hasLast || (s.EventNs >= st.lastEvent && s.Seq > st.lastSeq)
	var fl uint16
	if !inOrder {
		fl |= FlagOutOfOrder
	}
	if !finite || s.Value < cfg.Min {
		fl |= FlagCorrupt
	}
	if finite && (s.Value > cfg.Max ||
		(cfg.Nonneg && s.Value < 0) ||
		(cfg.Counter && st.hasValue && s.Value < st.lastValue)) {
		fl |= FlagOverflow
	}
	if finite && st.hasValue && math.Abs(s.Value-st.lastValue) > cfg.MaxStep {
		fl |= FlagCorrupt
	}
	if st.hasArrival && s.ArrivalNs > st.lastArrival &&
		satSub(s.ArrivalNs, st.lastArrival) > satMul(cfg.ExpectedIntervalNs, int64(cfg.InfrequentFactor)) {
		fl |= FlagInfrequent
	}
	if lagNs > cfg.MaxLagNs {
		fl |= FlagDelayed
	}

	// Staleness deadline (SPEC 5.1).
	if !st.hasArrival || s.ArrivalNs > st.lastArrival {
		st.hasArrival = true
		st.lastArrival = s.ArrivalNs
		st.deadline = satAdd(s.ArrivalNs, cfg.MaxGapNs())
		st.missing = false
		if st.deadline < f.minDeadline {
			f.minDeadline = st.deadline
		}
	}

	if inOrder {
		st.hasLast = true
		st.lastSeq = s.Seq
		st.lastEvent = s.EventNs
		if finite {
			st.hasValue = true
			st.lastValue = s.Value
		}
	}
	st.lastSnap = sn

	// Spike ladder window (SPEC 5.3).
	win := divEuclid(s.ArrivalNs, f.engine.WindowNs)
	budget := uint64(cfg.Budget)
	if !st.winInit {
		st.winInit = true
		st.win = win
		st.winCount = 0
	}
	if win > st.win {
		elapsed := satSub(win, st.win)
		if elapsed == 1 {
			if target(st.winCount, budget) < st.rung {
				st.rung--
			}
		} else {
			d := uint8(min(elapsed, 3))
			if st.rung > d {
				st.rung -= d
			} else {
				st.rung = 0
			}
		}
		st.win = win
		st.winCount = 0
	}
	st.winCount++
	if t := target(st.winCount, budget); t > st.rung {
		st.rung = t
	}
	if st.winCount > budget || globalHot {
		fl |= FlagTooRapid
	}

	// Cold bits (SPEC 6).
	if coldValid {
		fl |= r.Cold & ColdMask
	} else {
		fl |= FlagUnchecked
	}

	// Route by rung (SPEC 5.3).
	switch {
	case !finite || st.rung == 0:
		st.flushAgg(version, out)
		st.pushSample(version, sn, fl, annotateAction(fl), lagNs, out)
	case st.rung == 1:
		if st.agg.kind == aggRun && math.Float64bits(st.agg.last.value) == math.Float64bits(s.Value) {
			st.agg.add(sn, fl, lagNs)
		} else {
			st.flushAgg(version, out)
			st.agg.start(aggRun, win, sn, fl, lagNs)
		}
	case st.rung == 2:
		if st.agg.kind == aggSummary && st.agg.window == win {
			st.agg.add(sn, fl, lagNs)
		} else {
			st.flushAgg(version, out)
			st.agg.start(aggSummary, win, sn, fl, lagNs)
		}
	default:
		st.flushAgg(version, out)
		idx := st.sampleIdx
		st.sampleIdx++
		if idx%uint64(cfg.SampleKeep) == 0 {
			st.pushSample(version, sn, fl, ActionSample, lagNs, out)
		} else {
			st.carryCount++
			st.carryFlags |= fl
			st.carry = sn
		}
	}
}

// Retire flushes a series explicitly and frees its state.
func (f *Filter) Retire(series uint64, out Sink) {
	if slot, ok := f.index[series]; ok {
		f.retireSlot(slot, out)
	}
}

// Flush flushes every series in ascending id order (end of stream). State is kept.
func (f *Filter) Flush(out Sink) {
	version := f.table.Version
	f.flushIDs = f.flushIDs[:0]
	for id, slot := range f.index {
		f.flushIDs = append(f.flushIDs, idSlot{id, slot})
	}
	slices.SortFunc(f.flushIDs, func(a, b idSlot) int {
		switch {
		case a.id < b.id:
			return -1
		case a.id > b.id:
			return 1
		}
		return 0
	})
	for _, e := range f.flushIDs {
		st := &f.slots[e.slot]
		st.flushAgg(version, out)
		st.flushCarry(version, out)
	}
}

// advance sets stream time and fires due staleness deadlines (SPEC 5.1).
func (f *Filter) advance(t int64, out Sink) {
	if t > f.now {
		f.now = t
	}
	f.fireDue(f.now, out)
}

func (f *Filter) fireDue(now int64, out Sink) {
	if f.minDeadline > now {
		return
	}
	f.scratch = f.scratch[:0]
	next := int64(math.MaxInt64)
	for i := range f.slots {
		st := &f.slots[i]
		if st.live && st.deadline != math.MaxInt64 {
			if st.deadline <= now {
				f.scratch = append(f.scratch, dueEntry{st.deadline, st.id, uint32(i)})
			} else if st.deadline < next {
				next = st.deadline
			}
		}
	}
	slices.SortFunc(f.scratch, func(a, b dueEntry) int {
		if a.deadline != b.deadline {
			if a.deadline < b.deadline {
				return -1
			}
			return 1
		}
		switch {
		case a.id < b.id:
			return -1
		case a.id > b.id:
			return 1
		}
		return 0
	})
	f.minDeadline = next
	version := f.table.Version
	coldValid := f.table.ColdValid(now)
	for _, d := range f.scratch {
		coldBits := FlagUnchecked
		if coldValid {
			coldBits = f.table.Lookup(d.id).Cold & ColdMask
		}
		st := &f.slots[d.slot]
		st.flushAgg(version, out)
		sn := st.lastSnap
		out.Emit(Record{
			Kind:     KindMissing,
			Series:   d.id,
			SeqFirst: sn.seq,
			SeqLast:  sn.seq,
			TFirstNs: d.deadline,
			TLastNs:  d.deadline,
			Value:    sn.value,
			Min:      sn.value,
			Max:      sn.value,
			Sum:      sn.value,
			Verdict:  makeVerdict(FlagMissing|coldBits, ActionAnnotate, 0, 0, st.rung, version),
		})
		st.missing = true
		st.deadline = math.MaxInt64
	}
}

func (f *Filter) retireSlot(slot uint32, out Sink) {
	version := f.table.Version
	st := &f.slots[slot]
	st.flushAgg(version, out)
	st.flushCarry(version, out)
	id := st.id
	st.live = false
	st.deadline = math.MaxInt64
	delete(f.index, id)
	f.free = append(f.free, slot)
	f.live--
}

func (f *Filter) slotFor(id uint64) (uint32, bool) {
	if slot, ok := f.index[id]; ok {
		return slot, true
	}
	if len(f.free) == 0 {
		return 0, false
	}
	slot := f.free[len(f.free)-1]
	f.free = f.free[:len(f.free)-1]
	f.slots[slot] = freshState(id)
	f.slots[slot].live = true
	f.index[id] = slot
	f.live++
	return slot, true
}
