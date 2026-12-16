package core

import (
	"math"
)

// Sample is one input sample (SPEC.md 3.2).
type Sample struct {
	Series    uint64
	EventNs   int64
	ArrivalNs int64
	HasSeq    bool
	Seq       uint64
	Value     float64
}

// RecordKind is the kind of an output record (SPEC.md 5.3).
type RecordKind uint8

const (
	RecordSample RecordKind = iota
	RecordRun
	RecordSummary
	RecordMissing
)

// String returns the wire name of the kind.
func (k RecordKind) String() string {
	switch k {
	case RecordRun:
		return "run"
	case RecordSummary:
		return "summary"
	case RecordMissing:
		return "missing"
	}
	return "sample"
}

// ParseRecordKind is the inverse of RecordKind.String.
func ParseRecordKind(s string) (RecordKind, bool) {
	switch s {
	case "sample":
		return RecordSample, true
	case "run":
		return RecordRun, true
	case "summary":
		return RecordSummary, true
	case "missing":
		return RecordMissing, true
	}
	return 0, false
}

// Record is one output record: a verdict plus the values it stands for (SPEC.md 5.3).
type Record struct {
	Kind     RecordKind
	Series   uint64
	TFirstNs int64
	TLastNs  int64
	EventNs  int64
	Value    float64
	Count    uint32
	Sum      float64
	Min      float64
	Max      float64
	Sketch   Sketch
	Verdict  Verdict
}

// Emit receives output records. The record is only valid during the call.
type Emit func(r *Record)

// Stats are the counters the filter keeps about itself (ADR 7).
type Stats struct {
	Samples        uint64
	Records        uint64
	OverCapSamples uint64
	MissingFired   uint64
	Series         uint32
}

// pending is what a series is accumulating (SPEC.md 5.1, 5.2).
type pending uint8

const (
	pendNone pending = iota
	pendRun
	pendSummary
	pendDropped
)

// aggregate is the running summary of a run, summary or dropped set (SPEC.md 5.1).
type aggregate struct {
	count     uint32
	sum       float64
	min       float64
	max       float64
	last      float64
	tFirst    int64
	tLast     int64
	eventLast int64
	flags     uint16
	lagMs     uint32
	rung      Rung
	sketch    Sketch
}

func (a *aggregate) start(s *Sample, f uint16, lagMs uint32, rung Rung) {
	*a = aggregate{
		count:     1,
		sum:       s.Value,
		min:       s.Value,
		max:       s.Value,
		last:      s.Value,
		tFirst:    s.ArrivalNs,
		tLast:     s.ArrivalNs,
		eventLast: s.EventNs,
		flags:     f,
		lagMs:     lagMs,
		rung:      rung,
	}
	a.sketch.Add(s.Value)
}

func (a *aggregate) add(s *Sample, f uint16, lagMs uint32) {
	v := s.Value
	a.count = satAddU32(a.count, 1)
	a.sum += v
	// min and max ignore NaN; NaN only if every value was NaN.
	if !math.IsNaN(v) {
		if math.IsNaN(a.min) || v < a.min {
			a.min = v
		}
		if math.IsNaN(a.max) || v > a.max {
			a.max = v
		}
	}
	a.last = v
	a.tLast = s.ArrivalNs
	a.eventLast = s.EventNs
	a.flags |= f
	if lagMs > a.lagMs {
		a.lagMs = lagMs
	}
	a.sketch.Add(v)
}

// seriesState is the per-series state (SPEC.md 4.3, 5). Fields follow filter.rs.
type seriesState struct {
	id      uint64
	cfg     SeriesConfig
	budget  uint32
	heapPos int // position in Filter.heap, -1 when not armed

	hasLast     bool
	lastEventNs int64
	hasSeq      bool
	lastSeq     uint64
	hasValue    bool
	lastValue   float64

	deadlineNs int64

	windowInit  bool
	window      int64
	windowCount uint32
	rung        Rung
	sampleCtr   uint32
	pending     pending
	agg         aggregate
}

// wheelResNs is the resolution of the staleness clock. It only sets the granularity
// at which a tick is accepted; which deadlines fire is fixed by the spec.
const wheelResNs int64 = 100_000_000

// Filter is the hot path state machine: Observe, Tick and Flush (SPEC.md sections 3-6).
type Filter struct {
	table     ThresholdTable
	maxSeries int
	states    []seriesState
	index     map[uint64]int32
	// heap is a binary min-heap of armed series, keyed by (deadline, series id).
	heap []int32
	// fired is scratch space reused by Tick.
	fired []int32

	wheelStarted bool
	cursor       int64

	globalWindow int64
	globalInit   bool
	globalCount  uint32

	stats Stats
}

// NewFilter creates a filter that holds at most maxSeries series (ADR 7).
func NewFilter(table ThresholdTable, maxSeries int) *Filter {
	if maxSeries < 0 {
		maxSeries = 0
	}
	return &Filter{
		table:     table,
		maxSeries: maxSeries,
		states:    make([]seriesState, 0, maxSeries),
		index:     make(map[uint64]int32, maxSeries),
		heap:      make([]int32, 0, maxSeries),
		fired:     make([]int32, 0, maxSeries),
	}
}

// Table returns the table in force.
func (f *Filter) Table() ThresholdTable { return f.table }

// SetTable replaces the threshold table; effective budgets are recomputed (SPEC.md 7.1).
func (f *Filter) SetTable(t ThresholdTable) {
	f.table = t
	for i := range f.states {
		f.states[i].budget = t.Budget(f.states[i].cfg)
	}
}

// Stats returns the filter's own counters.
func (f *Filter) Stats() Stats {
	s := f.stats
	s.Series = uint32(len(f.states))
	return s
}

// Register declares a series and its thresholds. It returns false if the table is full.
func (f *Filter) Register(id uint64, cfg SeriesConfig) bool {
	i, ok := f.findOrInsert(id, &cfg)
	if !ok {
		return false
	}
	f.states[i].cfg = cfg
	f.states[i].budget = f.table.Budget(cfg)
	return true
}

// Contains reports whether a series is tracked.
func (f *Filter) Contains(id uint64) bool {
	_, ok := f.index[id]
	return ok
}

// RungOf returns the current rung of a series, if tracked.
func (f *Filter) RungOf(id uint64) (Rung, bool) {
	i, ok := f.index[id]
	if !ok {
		return 0, false
	}
	return f.states[i].rung, true
}

func (f *Filter) findOrInsert(id uint64, cfg *SeriesConfig) (int32, bool) {
	if i, ok := f.index[id]; ok {
		return i, true
	}
	if len(f.states) >= f.maxSeries {
		return 0, false
	}
	c := f.table.DefaultSeries
	if cfg != nil {
		c = *cfg
	}
	i := int32(len(f.states))
	f.states = append(f.states, seriesState{
		id:      id,
		cfg:     c,
		budget:  f.table.Budget(c),
		heapPos: -1,
	})
	f.index[id] = i
	return i, true
}

func (f *Filter) coldFlags(t int64) uint16 {
	switch f.table.ColdMode {
	case ColdRequired:
		if t > f.table.ColdValidUntilNs {
			return FlagUnchecked
		}
	}
	return 0
}

func (f *Filter) verdict(fl uint16, action Action, suppressed, lagMs uint32, rung Rung) Verdict {
	return Verdict{
		Confidence:       Confidence(fl, &f.table.Penalties),
		Action:           action,
		Flags:            fl,
		Suppressed:       suppressed,
		LagMs:            lagMs,
		FormatVersion:    FormatVersion,
		Rung:             rung,
		ThresholdVersion: f.table.Version,
	}
}

func targetRung(count, budget uint32) Rung {
	b := uint64(budget)
	c := uint64(count)
	switch {
	case c <= b:
		return RungPass
	case c <= 4*b:
		return RungDedup
	case c <= 16*b:
		return RungSummarise
	}
	return RungSample
}

// ---- deadline heap ---------------------------------------------------------------

func (f *Filter) heapLess(a, b int32) bool {
	x, y := &f.states[a], &f.states[b]
	if x.deadlineNs != y.deadlineNs {
		return x.deadlineNs < y.deadlineNs
	}
	return x.id < y.id
}

func (f *Filter) heapSwap(i, j int) {
	f.heap[i], f.heap[j] = f.heap[j], f.heap[i]
	f.states[f.heap[i]].heapPos = i
	f.states[f.heap[j]].heapPos = j
}

func (f *Filter) heapUp(j int) {
	for j > 0 {
		p := (j - 1) / 2
		if !f.heapLess(f.heap[j], f.heap[p]) {
			break
		}
		f.heapSwap(j, p)
		j = p
	}
}

func (f *Filter) heapDown(i int) {
	n := len(f.heap)
	for {
		l := 2*i + 1
		if l >= n {
			break
		}
		m := l
		if r := l + 1; r < n && f.heapLess(f.heap[r], f.heap[l]) {
			m = r
		}
		if !f.heapLess(f.heap[m], f.heap[i]) {
			break
		}
		f.heapSwap(i, m)
		i = m
	}
}

// arm sets a series' deadline and (re-)arms it: one missing record per arming.
func (f *Filter) arm(i int32, deadline int64) {
	st := &f.states[i]
	st.deadlineNs = deadline
	if st.heapPos >= 0 {
		f.heapDown(st.heapPos)
		f.heapUp(f.states[i].heapPos)
		return
	}
	f.heap = append(f.heap, i)
	st.heapPos = len(f.heap) - 1
	f.heapUp(st.heapPos)
}

// popMin removes and returns the armed series with the smallest (deadline, id).
func (f *Filter) popMin() int32 {
	top := f.heap[0]
	last := len(f.heap) - 1
	f.heapSwap(0, last)
	f.heap = f.heap[:last]
	f.states[top].heapPos = -1
	if last > 0 {
		f.heapDown(0)
	}
	return top
}

// ---- aggregates ------------------------------------------------------------------

// closePending emits the series' pending aggregate, if any (SPEC.md 5.2).
func (f *Filter) closePending(i int32, emit Emit) {
	st := &f.states[i]
	if st.pending == pendNone {
		return
	}
	pend := st.pending
	st.pending = pendNone
	a := st.agg
	kind, action := RecordSummary, ActionSample
	switch pend {
	case pendRun:
		kind, action = RecordRun, ActionDedup
	case pendSummary:
		action = ActionSummarise
	}
	fl := a.flags
	if a.count > 1 {
		fl |= FlagSummarised
	}
	r := Record{
		Kind:     kind,
		Series:   st.id,
		TFirstNs: a.tFirst,
		TLastNs:  a.tLast,
		EventNs:  a.eventLast,
		Value:    a.last,
		Count:    a.count,
		Sum:      a.sum,
		Min:      a.min,
		Max:      a.max,
		Sketch:   a.sketch,
		Verdict:  f.verdict(fl, action, a.count-1, a.lagMs, a.rung),
	}
	f.stats.Records++
	emit(&r)
}

func (f *Filter) emitSample(s *Sample, fl uint16, action Action, suppressed, lagMs uint32, rung Rung, emit Emit) {
	r := Record{
		Kind:     RecordSample,
		Series:   s.Series,
		TFirstNs: s.ArrivalNs,
		TLastNs:  s.ArrivalNs,
		EventNs:  s.EventNs,
		Value:    s.Value,
		Count:    1,
		Sum:      s.Value,
		Min:      s.Value,
		Max:      s.Value,
		Verdict:  f.verdict(fl, action, suppressed, lagMs, rung),
	}
	r.Sketch.Add(s.Value)
	f.stats.Records++
	emit(&r)
}

// ---- entry points ----------------------------------------------------------------

// Observe judges one sample and emits zero or more records (SPEC.md section 5).
func (f *Filter) Observe(s Sample, emit Emit) {
	f.stats.Samples++
	t := f.table
	windowNs := t.WindowNs
	if windowNs <= 0 {
		windowNs = 1
	}

	// 1. global window
	gw := floorDiv(s.ArrivalNs, windowNs)
	if !f.globalInit || gw > f.globalWindow {
		f.globalInit = true
		f.globalWindow = gw
		f.globalCount = 0
	}
	f.globalCount = satAddU32(f.globalCount, 1)
	globalRapid := f.globalCount > t.GlobalBudget

	lagNs := satSub(s.ArrivalNs, s.EventNs)
	lagMs := lagMsOf(lagNs)
	cold := f.coldFlags(s.ArrivalNs)

	// 2. lookup; fail open beyond the cap (ADR 7)
	i, ok := f.findOrInsert(s.Series, nil)
	if !ok {
		f.stats.OverCapSamples++
		f.stats.Records++
		fl := FlagUnchecked | cold
		r := Record{
			Kind:     RecordSample,
			Series:   s.Series,
			TFirstNs: s.ArrivalNs,
			TLastNs:  s.ArrivalNs,
			EventNs:  s.EventNs,
			Value:    s.Value,
			Count:    1,
			Sum:      s.Value,
			Min:      s.Value,
			Max:      s.Value,
			Verdict:  f.verdict(fl, ActionAnnotate, 0, lagMs, RungPass),
		}
		emit(&r)
		return
	}
	st := &f.states[i]
	cfg := st.cfg
	fl := cold

	// 3a. lag (hazard 8) and clock skew
	if lagNs > cfg.MaxLagNs {
		fl |= FlagDelayed
	}
	if lagNs < satNeg(cfg.MaxSkewNs) {
		fl |= FlagCorrupted
	}

	// 3b. order (hazard 5)
	ooo := false
	if s.HasSeq && st.hasSeq && s.Seq <= st.lastSeq {
		ooo = true
	}
	if st.hasLast && s.EventNs < st.lastEventNs {
		ooo = true
	}
	if ooo {
		fl |= FlagOutOfOrder
	}

	// 3c. value (hazards 3 and 4), first match wins
	v := s.Value
	valueOK := false
	switch {
	case math.IsNaN(v):
		fl |= FlagCorrupted
	case math.IsInf(v, 0):
		fl |= FlagOverflow
	case cfg.Kind == KindCounter && v < 0:
		fl |= FlagOverflow // sign flip of a counter
	case v < cfg.Min || v > cfg.Max:
		fl |= FlagCorrupted
	default:
		valueOK = true
		if cfg.Kind == KindCounter {
			if st.hasValue && !ooo && v < st.lastValue {
				fl |= FlagOverflow
			}
		} else if st.hasValue && !ooo && math.Abs(v-st.lastValue) > cfg.MaxStep {
			fl |= FlagCorrupted
		}
	}

	// 3d. interval (hazard 7)
	if st.hasLast && !ooo {
		gap := satSub(s.EventNs, st.lastEventNs)
		if gap > satMul(t.InfrequentFactor, cfg.ExpectedIntervalNs) {
			fl |= FlagInfrequent
		}
	}

	// 3e. window and ladder (hazard 6, ADR 6)
	w := floorDiv(s.ArrivalNs, windowNs)
	if !st.windowInit || w > st.window {
		f.closePending(i, emit)
		if st.windowInit {
			elapsed := w - st.window
			down := elapsed
			if down > 3 {
				down = 3
			}
			r := int(st.rung) - int(down)
			if r < 0 {
				r = 0
			}
			if Rung(r) != st.rung {
				st.rung = Rung(r)
				st.sampleCtr = 0
			}
		}
		st.windowInit = true
		st.window = w
		st.windowCount = 0
	}
	st.windowCount = satAddU32(st.windowCount, 1)
	tgt := targetRung(st.windowCount, st.budget)
	if st.windowCount > st.budget || globalRapid {
		fl |= FlagTooRapid
	}
	if tgt > st.rung {
		f.closePending(i, emit)
		st.rung = tgt
		st.sampleCtr = 0
	}

	// 4. state update: out-of-order samples change no order or value state
	if !ooo {
		st.hasLast = true
		st.lastEventNs = s.EventNs
		if s.HasSeq {
			st.hasSeq = true
			st.lastSeq = s.Seq
		}
		if valueOK {
			st.hasValue = true
			st.lastValue = v
		}
	}
	rung := st.rung

	// 5. staleness deadline (hazard 1)
	deadline := satAdd(s.ArrivalNs, satMul(t.MissingFactor, cfg.ExpectedIntervalNs))
	if !f.wheelStarted {
		f.wheelStarted = true
		f.cursor = floorDiv(s.ArrivalNs, wheelResNs)
	}
	f.arm(i, deadline)

	// 6. emit according to rung
	switch rung {
	case RungPass:
		action := ActionPass
		if fl != 0 {
			action = ActionAnnotate
		}
		f.emitSample(&s, fl, action, 0, lagMs, rung, emit)
	case RungDedup:
		if st.pending == pendRun && math.Float64bits(st.agg.last) == math.Float64bits(v) {
			st.agg.add(&s, fl, lagMs)
		} else {
			f.closePending(i, emit)
			st.pending = pendRun
			st.agg.start(&s, fl, lagMs, rung)
		}
	case RungSummarise:
		if st.pending == pendSummary {
			st.agg.add(&s, fl, lagMs)
		} else {
			st.pending = pendSummary
			st.agg.start(&s, fl, lagMs, rung)
		}
	case RungSample:
		keep := t.SampleKeep
		if keep == 0 {
			keep = 1
		}
		ctr := st.sampleCtr
		if uint64(ctr)+1 >= uint64(keep) {
			st.sampleCtr = 0
		} else {
			st.sampleCtr = ctr + 1
		}
		if ctr == 0 {
			ff, sup, lag := fl, uint32(0), lagMs
			if st.pending == pendDropped {
				st.pending = pendNone
				ff |= st.agg.flags
				sup = st.agg.count
				if st.agg.lagMs > lag {
					lag = st.agg.lagMs
				}
			}
			if sup > 0 {
				ff |= FlagSummarised
			}
			f.emitSample(&s, ff, ActionSample, sup, lag, rung, emit)
		} else if st.pending == pendDropped {
			st.agg.add(&s, fl, lagMs)
		} else {
			st.pending = pendDropped
			st.agg.start(&s, fl, lagMs, rung)
		}
	}
}

// Tick advances stream time to nowNs (SPEC.md section 6). Every armed series whose
// deadline is <= nowNs closes its pending aggregate and emits one missing record, in
// ascending (deadline, series id) order. An earlier tick is ignored.
func (f *Filter) Tick(nowNs int64, emit Emit) {
	target := floorDiv(nowNs, wheelResNs)
	if !f.wheelStarted {
		f.wheelStarted = true
		f.cursor = target
		return
	}
	if target < f.cursor {
		return
	}
	f.cursor = target

	fired := f.fired[:0]
	for len(f.heap) > 0 && f.states[f.heap[0]].deadlineNs <= nowNs {
		fired = append(fired, f.popMin())
	}
	f.fired = fired

	for _, i := range fired {
		f.closePending(i, emit)
		st := &f.states[i]
		dl := st.deadlineNs
		fl := FlagMissing | f.coldFlags(dl)
		r := Record{
			Kind:     RecordMissing,
			Series:   st.id,
			TFirstNs: dl,
			TLastNs:  dl,
			EventNs:  st.lastEventNs,
			Value:    math.NaN(),
			Min:      math.NaN(),
			Max:      math.NaN(),
			Verdict:  f.verdict(fl, ActionAnnotate, 0, lagMsOf(satSub(dl, st.lastEventNs)), st.rung),
		}
		f.stats.Records++
		f.stats.MissingFired++
		emit(&r)
	}
}

// Flush closes every pending aggregate, in series registration order (SPEC.md 3.3).
func (f *Filter) Flush(emit Emit) {
	for i := range f.states {
		f.closePending(int32(i), emit)
	}
}
