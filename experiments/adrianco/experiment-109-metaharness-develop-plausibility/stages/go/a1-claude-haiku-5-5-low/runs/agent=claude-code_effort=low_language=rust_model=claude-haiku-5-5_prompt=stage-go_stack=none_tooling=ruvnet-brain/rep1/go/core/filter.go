package core

import "math"

// RecordKind is the kind of an output record (SPEC.md 5.3).
type RecordKind uint8

const (
	KindSampleRecord RecordKind = iota
	KindRun
	KindSummary
	KindMissing
)

// Name returns "sample", "run", "summary" or "missing".
func (k RecordKind) Name() string {
	return [...]string{"sample", "run", "summary", "missing"}[k]
}

// RecordKindFromName parses a record kind name.
func RecordKindFromName(s string) (RecordKind, bool) {
	switch s {
	case "sample":
		return KindSampleRecord, true
	case "run":
		return KindRun, true
	case "summary":
		return KindSummary, true
	case "missing":
		return KindMissing, true
	}
	return 0, false
}

// Sample is one input sample (SPEC.md 3.2). HasSeq says whether Seq is present.
type Sample struct {
	Series    uint64
	EventNs   int64
	ArrivalNs int64
	HasSeq    bool
	Seq       uint64
	Value     float64
}

// Record is one output record: a verdict plus the values it stands for (SPEC.md 5.3).
type Record struct {
	Kind    RecordKind
	Series  uint64
	TFirst  int64
	TLast   int64
	EventNs int64
	Value   float64
	Count   uint32
	Sum     float64
	Min     float64
	Max     float64
	Sketch  Sketch
	Verdict Verdict
}

// Sink receives output records. The record is only valid during the call.
type Sink func(r *Record)

// Stats are counters the filter keeps about itself (ADR 7).
type Stats struct {
	Samples        uint64
	Records        uint64
	OverCapSamples uint64
	MissingFired   uint64
}

type pendingKind uint8

const (
	pendNone pendingKind = iota
	pendRun
	pendSummary
	pendDropped
)

type agg struct {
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

func newAgg() agg {
	return agg{min: math.NaN(), max: math.NaN(), last: math.NaN()}
}

func (a *agg) start(s *Sample, f uint16, lagMs uint32, rung Rung) {
	*a = newAgg()
	a.count = 1
	a.sum = s.Value
	a.min = s.Value
	a.max = s.Value
	a.last = s.Value
	a.tFirst = s.ArrivalNs
	a.tLast = s.ArrivalNs
	a.eventLast = s.EventNs
	a.flags = f
	a.lagMs = lagMs
	a.rung = rung
	a.sketch.Add(s.Value)
}

func (a *agg) add(s *Sample, f uint16, lagMs uint32) {
	v := s.Value
	a.count = satAddU32(a.count, 1)
	a.sum += v
	// min/max ignore NaN; NaN only if every value was NaN.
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

type seriesState struct {
	id          uint64
	cfg         SeriesConfig
	budget      uint32
	hasLast     bool
	lastEvent   int64
	hasSeq      bool
	lastSeq     uint64
	hasValue    bool
	lastValue   float64
	deadline    int64
	armed       bool
	hpos        int32 // position in the deadline heap; -1 when not queued
	windowInit  bool
	window      int64
	windowCount uint32
	rung        Rung
	sampleCtr   uint32
	pending     pendingKind
	agg         agg
}

// Filter is the plausibility hot path (SPEC.md sections 3 to 6). Memory is allocated
// in NewFilter; Observe, Tick and Flush do not allocate once the series table is full
// or no new series arrive.
type Filter struct {
	table      Table
	maxSeries  int
	index      []int32 // open addressing, power-of-two size; -1 = empty
	mask       uint64
	states     []seriesState
	heap       []int32 // min-heap of armed series indices, ordered by (deadline, id)
	scratch    []int32
	started    bool  // stream time has been seen (SPEC 6: first observe starts the clock)
	tickCursor int64 // tick granularity cursor, as in the Rust timer wheel
	globalWin  int64
	globalInit bool
	globalCnt  uint32
	stats      Stats
}

const tickResNs int64 = 100_000_000

// NewFilter creates a filter that tracks at most maxSeries series.
func NewFilter(table Table, maxSeries int) *Filter {
	if maxSeries > math.MaxUint32-1 {
		maxSeries = math.MaxUint32 - 1
	}
	size := 1
	for size < maxSeries*2 || size < 2 {
		size <<= 1
	}
	index := make([]int32, size)
	for i := range index {
		index[i] = -1
	}
	return &Filter{
		table:     table,
		maxSeries: maxSeries,
		index:     index,
		mask:      uint64(size - 1),
		states:    make([]seriesState, 0, maxSeries),
		heap:      make([]int32, 0, maxSeries),
		scratch:   make([]int32, 0, maxSeries),
	}
}

// Table returns the table in force.
func (f *Filter) Table() Table { return f.table }

// SetTable replaces the threshold table; effective budgets are recomputed (SPEC 4.2).
func (f *Filter) SetTable(t Table) {
	f.table = t
	for i := range f.states {
		f.states[i].budget = t.Budget(&f.states[i].cfg)
	}
}

// Stats returns the filter's self-counters.
func (f *Filter) Stats() Stats { return f.stats }

// SeriesCount is the number of tracked series.
func (f *Filter) SeriesCount() int { return len(f.states) }

func hashID(id uint64) uint64 {
	x := id ^ (id >> 33)
	return x * 0x9E3779B97F4A7C15
}

func (f *Filter) find(id uint64) int32 {
	i := hashID(id) & f.mask
	for {
		e := f.index[i]
		if e < 0 {
			return -1
		}
		if f.states[e].id == id {
			return e
		}
		i = (i + 1) & f.mask
	}
}

// findOrInsert returns the state index, inserting a series with cfg when it is new.
// It returns -1 when the table is full (fail open, ADR 7).
func (f *Filter) findOrInsert(id uint64, cfg *SeriesConfig) int32 {
	i := hashID(id) & f.mask
	for {
		e := f.index[i]
		if e < 0 {
			break
		}
		if f.states[e].id == id {
			return e
		}
		i = (i + 1) & f.mask
	}
	if len(f.states) >= f.maxSeries {
		return -1
	}
	c := f.table.DefaultSeries
	if cfg != nil {
		c = *cfg
	}
	idx := int32(len(f.states))
	f.states = append(f.states, seriesState{
		id:     id,
		cfg:    c,
		budget: f.table.Budget(&c),
		hpos:   -1,
		agg:    newAgg(),
	})
	f.index[i] = idx
	return idx
}

// Register declares a series and its thresholds. It returns false if the table is full.
func (f *Filter) Register(id uint64, cfg SeriesConfig) bool {
	i := f.findOrInsert(id, &cfg)
	if i < 0 {
		return false
	}
	f.states[i].cfg = cfg
	f.states[i].budget = f.table.Budget(&cfg)
	return true
}

// Contains reports whether a series is tracked.
func (f *Filter) Contains(id uint64) bool { return f.find(id) >= 0 }

// RungOf returns the current rung of a series.
func (f *Filter) RungOf(id uint64) (Rung, bool) {
	i := f.find(id)
	if i < 0 {
		return 0, false
	}
	return f.states[i].rung, true
}

func (f *Filter) coldFlags(t int64) uint16 {
	if f.table.ColdMode == ColdRequired && t > f.table.ColdValidUntilNs {
		return FlagUnchecked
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

// ---- deadline heap ------------------------------------------------------------------

func (f *Filter) heapLess(a, b int32) bool {
	sa, sb := &f.states[a], &f.states[b]
	if sa.deadline != sb.deadline {
		return sa.deadline < sb.deadline
	}
	return sa.id < sb.id
}

func (f *Filter) heapSwap(x, y int) {
	f.heap[x], f.heap[y] = f.heap[y], f.heap[x]
	f.states[f.heap[x]].hpos = int32(x)
	f.states[f.heap[y]].hpos = int32(y)
}

func (f *Filter) heapUp(x int) {
	for x > 0 {
		p := (x - 1) / 2
		if !f.heapLess(f.heap[x], f.heap[p]) {
			break
		}
		f.heapSwap(x, p)
		x = p
	}
}

func (f *Filter) heapDown(x int) {
	n := len(f.heap)
	for {
		l := 2*x + 1
		if l >= n {
			return
		}
		m := l
		if r := l + 1; r < n && f.heapLess(f.heap[r], f.heap[l]) {
			m = r
		}
		if !f.heapLess(f.heap[m], f.heap[x]) {
			return
		}
		f.heapSwap(x, m)
		x = m
	}
}

// arm (re-)sets the series deadline (SPEC 5 step 5, 6).
func (f *Filter) arm(i int32, deadline int64) {
	st := &f.states[i]
	st.deadline = deadline
	st.armed = true
	if st.hpos < 0 {
		f.heap = append(f.heap, i)
		st.hpos = int32(len(f.heap) - 1)
		f.heapUp(len(f.heap) - 1)
		return
	}
	f.heapUp(int(st.hpos))
	f.heapDown(int(f.states[i].hpos))
}

// disarm removes the series from the deadline heap.
func (f *Filter) disarm(i int32) {
	st := &f.states[i]
	p := int(st.hpos)
	last := len(f.heap) - 1
	if p != last {
		f.heapSwap(p, last)
	}
	f.heap = f.heap[:last]
	st.hpos = -1
	st.armed = false
	if p < last {
		f.heapDown(p)
		f.heapUp(p)
	}
}

// ---- aggregates ----------------------------------------------------------------------

// closePending emits the series' pending aggregate, if any (SPEC 5.2).
func (f *Filter) closePending(i int32, sink Sink) {
	st := &f.states[i]
	if st.pending == pendNone {
		return
	}
	pend := st.pending
	st.pending = pendNone
	a := st.agg
	var kind RecordKind
	var action Action
	switch pend {
	case pendRun:
		kind, action = KindRun, ActionDedup
	case pendSummary:
		kind, action = KindSummary, ActionSummarise
	default:
		kind, action = KindSummary, ActionSample
	}
	fl := a.flags
	if a.count > 1 {
		fl |= FlagSummarised
	}
	r := Record{
		Kind:    kind,
		Series:  st.id,
		TFirst:  a.tFirst,
		TLast:   a.tLast,
		EventNs: a.eventLast,
		Value:   a.last,
		Count:   a.count,
		Sum:     a.sum,
		Min:     a.min,
		Max:     a.max,
		Sketch:  a.sketch,
		Verdict: f.verdict(fl, action, a.count-1, a.lagMs, a.rung),
	}
	f.stats.Records++
	sink(&r)
}

func (f *Filter) emitSample(s *Sample, fl uint16, action Action, suppressed, lagMs uint32, rung Rung, sink Sink) {
	var sk Sketch
	sk.Add(s.Value)
	r := Record{
		Kind:    KindSampleRecord,
		Series:  s.Series,
		TFirst:  s.ArrivalNs,
		TLast:   s.ArrivalNs,
		EventNs: s.EventNs,
		Value:   s.Value,
		Count:   1,
		Sum:     s.Value,
		Min:     s.Value,
		Max:     s.Value,
		Sketch:  sk,
		Verdict: f.verdict(fl, action, suppressed, lagMs, rung),
	}
	f.stats.Records++
	sink(&r)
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
	default:
		return RungSample
	}
}

// Observe judges one sample and emits zero or more records (SPEC.md section 5).
func (f *Filter) Observe(s *Sample, sink Sink) {
	f.stats.Samples++
	t := f.table
	windowNs := t.WindowNs
	if windowNs <= 0 {
		windowNs = 1
	}

	// 1. global window
	gw := floorDiv(s.ArrivalNs, windowNs)
	if !f.globalInit || gw > f.globalWin {
		f.globalInit = true
		f.globalWin = gw
		f.globalCnt = 0
	}
	f.globalCnt = satAddU32(f.globalCnt, 1)
	globalRapid := f.globalCnt > t.GlobalBudget

	lagNs := satSub(s.ArrivalNs, s.EventNs)
	lagMs := lagMsOf(lagNs)
	cold := f.coldFlags(s.ArrivalNs)

	// 2. lookup; fail open beyond the cap
	i := f.findOrInsert(s.Series, nil)
	if i < 0 {
		f.stats.OverCapSamples++
		f.stats.Records++
		fl := FlagUnchecked | cold
		r := Record{
			Kind:    KindSampleRecord,
			Series:  s.Series,
			TFirst:  s.ArrivalNs,
			TLast:   s.ArrivalNs,
			EventNs: s.EventNs,
			Value:   s.Value,
			Count:   1,
			Sum:     s.Value,
			Min:     s.Value,
			Max:     s.Value,
			Verdict: f.verdict(fl, ActionAnnotate, 0, lagMs, RungPass),
		}
		sink(&r)
		return
	}

	st := &f.states[i]
	cfg := st.cfg
	fl := cold

	// 3a. lag (hazard 8) and clock skew (hazard 4)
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
	if st.hasLast && s.EventNs < st.lastEvent {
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
		fl |= FlagOverflow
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
		gap := satSub(s.EventNs, st.lastEvent)
		if gap > satMul(t.InfrequentFactor, cfg.ExpectedIntervalNs) {
			fl |= FlagInfrequent
		}
	}

	// 3e. window and ladder (hazard 6, ADR 6)
	w := floorDiv(s.ArrivalNs, windowNs)
	if !st.windowInit || w > st.window {
		f.closePending(i, sink)
		st = &f.states[i]
		if st.windowInit {
			elapsed := w - st.window
			down := elapsed
			if elapsed > 3 {
				down = 3
			}
			r := int64(st.rung) - down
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
		f.closePending(i, sink)
		st = &f.states[i]
		st.rung = tgt
		st.sampleCtr = 0
	}

	// 4. state update: out-of-order samples change none of it
	if !ooo {
		st.hasLast = true
		st.lastEvent = s.EventNs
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
	if !f.started {
		f.started = true
		f.tickCursor = floorDiv(s.ArrivalNs, tickResNs)
	}
	f.arm(i, deadline)

	// 6. emit by rung
	switch rung {
	case RungPass:
		action := ActionPass
		if fl != 0 {
			action = ActionAnnotate
		}
		f.emitSample(s, fl, action, 0, lagMs, rung, sink)
	case RungDedup:
		st = &f.states[i]
		if st.pending == pendRun && math.Float64bits(st.agg.last) == math.Float64bits(v) {
			st.agg.add(s, fl, lagMs)
		} else {
			f.closePending(i, sink)
			st = &f.states[i]
			st.pending = pendRun
			st.agg.start(s, fl, lagMs, rung)
		}
	case RungSummarise:
		st = &f.states[i]
		if st.pending == pendSummary {
			st.agg.add(s, fl, lagMs)
		} else {
			st.pending = pendSummary
			st.agg.start(s, fl, lagMs, rung)
		}
	case RungSample:
		keep := t.SampleKeep
		if keep == 0 {
			keep = 1
		}
		st = &f.states[i]
		ctr := st.sampleCtr
		if ctr+1 >= keep {
			st.sampleCtr = 0
		} else {
			st.sampleCtr = ctr + 1
		}
		if ctr == 0 {
			ff := fl
			var sup uint32
			lag := lagMs
			if st.pending == pendDropped {
				st.pending = pendNone
				ff = fl | st.agg.flags
				sup = st.agg.count
				if st.agg.lagMs > lag {
					lag = st.agg.lagMs
				}
			}
			if sup > 0 {
				ff |= FlagSummarised
			}
			f.emitSample(s, ff, ActionSample, sup, lag, rung, sink)
		} else if st.pending == pendDropped {
			st.agg.add(s, fl, lagMs)
		} else {
			st.pending = pendDropped
			st.agg.start(s, fl, lagMs, rung)
		}
	}
}

// Tick advances stream time to nowNs. Every armed series whose deadline is <= nowNs
// closes its pending aggregate and emits one missing record, in ascending
// (deadline, series id) order. A tick earlier than the previous one is ignored.
func (f *Filter) Tick(nowNs int64, sink Sink) {
	target := floorDiv(nowNs, tickResNs)
	if !f.started {
		f.started = true
		f.tickCursor = target
		return
	}
	if target < f.tickCursor {
		return
	}
	f.tickCursor = target

	f.scratch = f.scratch[:0]
	for len(f.heap) > 0 {
		i := f.heap[0]
		if f.states[i].deadline > nowNs {
			break
		}
		f.disarm(i)
		f.scratch = append(f.scratch, i)
	}
	for _, i := range f.scratch {
		f.closePending(i, sink)
		st := &f.states[i]
		dl := st.deadline
		fl := FlagMissing | f.coldFlags(dl)
		r := Record{
			Kind:    KindMissing,
			Series:  st.id,
			TFirst:  dl,
			TLast:   dl,
			EventNs: st.lastEvent,
			Value:   math.NaN(),
			Min:     math.NaN(),
			Max:     math.NaN(),
			Verdict: f.verdict(fl, ActionAnnotate, 0, lagMsOf(satSub(dl, st.lastEvent)), st.rung),
		}
		f.stats.Records++
		f.stats.MissingFired++
		sink(&r)
	}
	f.scratch = f.scratch[:0]
}

// Flush closes every pending aggregate, in series registration order (SPEC 3.3).
func (f *Filter) Flush(sink Sink) {
	for i := range f.states {
		f.closePending(int32(i), sink)
	}
}
