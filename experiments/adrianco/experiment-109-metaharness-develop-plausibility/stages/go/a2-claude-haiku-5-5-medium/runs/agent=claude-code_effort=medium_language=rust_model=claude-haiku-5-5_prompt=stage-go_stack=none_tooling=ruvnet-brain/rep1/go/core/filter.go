package plausibility

import "math"

// Sample is one input observation (SPEC.md 3.2). HasSeq reports whether Seq is set.
type Sample struct {
	Series    uint64
	EventNs   int64
	ArrivalNs int64
	HasSeq    bool
	Seq       uint64
	Value     float64
}

// RecordKind classifies an output record (SPEC.md 5.3).
type RecordKind uint8

const (
	KindSample RecordKind = iota
	KindRun
	KindSummary
	KindMissing
)

var recordKindNames = [...]string{"sample", "run", "summary", "missing"}

// String returns the JSON Lines kind name.
func (k RecordKind) String() string {
	if int(k) < len(recordKindNames) {
		return recordKindNames[k]
	}
	return "invalid"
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

// Sink receives output records. The record is only valid for the duration of the call:
// the filter reuses one buffer so that emitting a record does not allocate.
type Sink func(r *Record)

// Stats are the filter's own counters (ADR 7).
type Stats struct {
	Samples        uint64
	Records        uint64
	OverCapSamples uint64
	MissingFired   uint64
	Series         uint32
}

type pendingKind uint8

const (
	pendNone pendingKind = iota
	pendRun
	pendSummary
	pendDropped
)

// agg is an open aggregate (SPEC.md 5.1).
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

func (a *agg) start(s *Sample, f uint16, lagMs uint32, r Rung) {
	*a = agg{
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
		rung:      r,
	}
	a.sketch.Add(s.Value)
}

func (a *agg) add(s *Sample, f uint16, lagMs uint32) {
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

// seriesState is the per-series state of the hot path (SPEC.md sections 4 and 5).
type seriesState struct {
	id          uint64
	cfg         SeriesConfig
	budget      uint32
	hasLast     bool
	lastEventNs int64
	hasSeq      bool
	lastSeq     uint64
	hasValue    bool
	lastValue   float64
	deadlineNs  int64
	armed       bool
	heapPos     int32
	windowInit  bool
	window      int64
	windowCount uint32
	rung        Rung
	sampleCtr   uint32
	pending     pendingKind
	agg         agg
}

// Filter is the hot path. Every buffer is allocated in NewFilter; Observe, Tick and
// Flush do not allocate once the series table is populated.
type Filter struct {
	table     Table
	maxSeries int
	index     map[uint64]int32
	states    []seriesState

	// Armed series ordered by (deadlineNs, id): a binary min-heap of state indexes.
	// It replaces the Rust timer wheel; the set and order of fired series are the same
	// (SPEC.md 6), and the cursor rule below reproduces the Rust early-return exactly.
	heap         []int32
	wheelCursor  int64
	wheelStarted bool
	scratch      []int32

	globalWindow int64
	globalInit   bool
	globalCount  uint32

	stats Stats
	rec   Record // reused output buffer
}

const wheelResNs int64 = 100_000_000 // the tick granularity of the Rust wheel

// NewFilter creates a filter holding at most maxSeries series.
func NewFilter(table Table, maxSeries int) *Filter {
	if maxSeries < 0 {
		maxSeries = 0
	}
	if maxSeries > math.MaxUint32-1 {
		maxSeries = math.MaxUint32 - 1
	}
	return &Filter{
		table:     table,
		maxSeries: maxSeries,
		index:     make(map[uint64]int32, maxSeries),
		states:    make([]seriesState, 0, maxSeries),
		heap:      make([]int32, 0, maxSeries),
		scratch:   make([]int32, 0, maxSeries),
	}
}

// Table returns the table in force.
func (f *Filter) Table() Table { return f.table }

// SetTable replaces the threshold table and recomputes every series budget.
func (f *Filter) SetTable(t Table) {
	f.table = t
	for i := range f.states {
		f.states[i].budget = t.Budget(&f.states[i].cfg)
	}
}

// Stats returns the filter's counters.
func (f *Filter) Stats() Stats {
	s := f.stats
	s.Series = uint32(len(f.states))
	return s
}

// Tracked reports whether the series holds state in this filter.
func (f *Filter) Tracked(id uint64) bool {
	_, ok := f.index[id]
	return ok
}

// Register declares a series and its thresholds. It returns false if the table is full.
func (f *Filter) Register(id uint64, cfg SeriesConfig) bool {
	i, ok := f.findOrInsert(id, &cfg)
	if !ok {
		return false
	}
	f.states[i].cfg = cfg
	f.states[i].budget = f.table.Budget(&cfg)
	return true
}

func (f *Filter) findOrInsert(id uint64, cfg *SeriesConfig) (int, bool) {
	if i, ok := f.index[id]; ok {
		return int(i), true
	}
	if len(f.states) >= f.maxSeries {
		return 0, false
	}
	c := f.table.DefaultSeries
	if cfg != nil {
		c = *cfg
	}
	idx := len(f.states)
	f.states = append(f.states, seriesState{
		id:      id,
		cfg:     c,
		budget:  f.table.Budget(&c),
		heapPos: -1,
	})
	f.index[id] = int32(idx)
	return idx, true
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

// ---- deadline heap -------------------------------------------------------------------

func (f *Filter) heapLess(a, b int32) bool {
	sa, sb := &f.states[a], &f.states[b]
	if sa.deadlineNs != sb.deadlineNs {
		return sa.deadlineNs < sb.deadlineNs
	}
	return sa.id < sb.id
}

func (f *Filter) heapSwap(i, j int) {
	f.heap[i], f.heap[j] = f.heap[j], f.heap[i]
	f.states[f.heap[i]].heapPos = int32(i)
	f.states[f.heap[j]].heapPos = int32(j)
}

func (f *Filter) heapUp(i int) {
	for i > 0 {
		p := (i - 1) / 2
		if !f.heapLess(f.heap[i], f.heap[p]) {
			break
		}
		f.heapSwap(i, p)
		i = p
	}
}

func (f *Filter) heapDown(i int) {
	n := len(f.heap)
	for {
		l := 2*i + 1
		if l >= n {
			return
		}
		m := l
		if r := l + 1; r < n && f.heapLess(f.heap[r], f.heap[l]) {
			m = r
		}
		if !f.heapLess(f.heap[m], f.heap[i]) {
			return
		}
		f.heapSwap(i, m)
		i = m
	}
}

// armAt sets series i's deadline and (re-)arms it.
func (f *Filter) armAt(i int32, deadline int64) {
	s := &f.states[i]
	s.deadlineNs = deadline
	if s.armed {
		f.heapDown(int(s.heapPos))
		f.heapUp(int(f.states[i].heapPos))
		return
	}
	s.armed = true
	f.heap = append(f.heap, i)
	s.heapPos = int32(len(f.heap) - 1)
	f.heapUp(int(s.heapPos))
}

// popMin removes and returns the earliest armed series.
func (f *Filter) popMin() int32 {
	top := f.heap[0]
	last := len(f.heap) - 1
	f.heapSwap(0, last)
	f.heap = f.heap[:last]
	f.states[top].armed = false
	f.states[top].heapPos = -1
	if last > 0 {
		f.heapDown(0)
	}
	return top
}

// ---- aggregates ----------------------------------------------------------------------

// closePending closes series i's pending aggregate, if any, and emits its record.
func (f *Filter) closePending(i int32, out Sink) {
	st := &f.states[i]
	pend := st.pending
	if pend == pendNone {
		return
	}
	st.pending = pendNone
	a := &st.agg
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
	r := &f.rec
	r.Kind = kind
	r.Series = st.id
	r.TFirstNs = a.tFirst
	r.TLastNs = a.tLast
	r.EventNs = a.eventLast
	r.Value = a.last
	r.Count = a.count
	r.Sum = a.sum
	r.Min = a.min
	r.Max = a.max
	r.Sketch = a.sketch
	r.Verdict = f.verdict(fl, action, a.count-1, a.lagMs, a.rung)
	f.stats.Records++
	out(r)
}

// emitSample emits a record for one sample (kind sample, one value).
func (f *Filter) emitSample(s *Sample, fl uint16, action Action, suppressed, lagMs uint32, rung Rung, out Sink) {
	r := &f.rec
	r.Kind = KindSample
	r.Series = s.Series
	r.TFirstNs = s.ArrivalNs
	r.TLastNs = s.ArrivalNs
	r.EventNs = s.EventNs
	r.Value = s.Value
	r.Count = 1
	r.Sum = s.Value
	r.Min = s.Value
	r.Max = s.Value
	r.Sketch = Sketch{}
	r.Sketch.Add(s.Value)
	r.Verdict = f.verdict(fl, action, suppressed, lagMs, rung)
	f.stats.Records++
	out(r)
}

// ---- entry points --------------------------------------------------------------------

// Observe judges one sample and emits zero or more records (SPEC.md section 5).
func (f *Filter) Observe(s *Sample, out Sink) {
	f.stats.Samples++
	t := &f.table
	windowNs := t.WindowNs
	if windowNs <= 0 {
		windowNs = 1
	}

	// 1. global window
	gw := divFloor(s.ArrivalNs, windowNs)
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
	idx, ok := f.findOrInsert(s.Series, nil)
	if !ok {
		f.stats.OverCapSamples++
		f.stats.Records++
		r := &f.rec
		r.Kind = KindSample
		r.Series = s.Series
		r.TFirstNs = s.ArrivalNs
		r.TLastNs = s.ArrivalNs
		r.EventNs = s.EventNs
		r.Value = s.Value
		r.Count = 1
		r.Sum = s.Value
		r.Min = s.Value
		r.Max = s.Value
		r.Sketch = Sketch{}
		r.Verdict = f.verdict(FlagUnchecked|cold, ActionAnnotate, 0, lagMs, RungPass)
		out(r)
		return
	}
	i := int32(idx)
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
	w := divFloor(s.ArrivalNs, windowNs)
	if !st.windowInit || w > st.window {
		f.closePending(i, out)
		if st.windowInit {
			elapsed := w - st.window
			down := 3
			if elapsed <= 3 {
				down = int(elapsed)
			}
			r := int(st.rung) - down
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
		f.closePending(i, out)
		st.rung = tgt
		st.sampleCtr = 0
	}

	// 4. order and value state (out-of-order samples change none of it)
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
		f.wheelCursor = divFloor(s.ArrivalNs, wheelResNs)
	}
	f.armAt(i, deadline)

	// 6. emit according to the rung
	switch rung {
	case RungPass:
		action := ActionPass
		if fl != 0 {
			action = ActionAnnotate
		}
		f.emitSample(s, fl, action, 0, lagMs, rung, out)
	case RungDedup:
		if st.pending == pendRun && math.Float64bits(st.agg.last) == math.Float64bits(v) {
			st.agg.add(s, fl, lagMs)
		} else {
			f.closePending(i, out)
			st.pending = pendRun
			st.agg.start(s, fl, lagMs, rung)
		}
	case RungSummarise:
		if st.pending == pendSummary {
			st.agg.add(s, fl, lagMs)
		} else {
			st.pending = pendSummary
			st.agg.start(s, fl, lagMs, rung)
		}
	default: // RungSample
		keep := uint64(t.SampleKeep)
		if keep == 0 {
			keep = 1
		}
		ctr := uint64(st.sampleCtr)
		if ctr+1 >= keep {
			st.sampleCtr = 0
		} else {
			st.sampleCtr = uint32(ctr + 1)
		}
		if ctr == 0 {
			ff := fl
			var sup uint32
			lag := lagMs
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
			f.emitSample(s, ff, ActionSample, sup, lag, rung, out)
		} else if st.pending == pendDropped {
			st.agg.add(s, fl, lagMs)
		} else {
			st.pending = pendDropped
			st.agg.start(s, fl, lagMs, rung)
		}
	}
}

// Tick advances stream time to nowNs (SPEC.md section 6): every armed series whose
// deadline is <= nowNs closes its pending aggregate and emits one missing record, in
// ascending (deadline, series id) order. A tick earlier than the previous one is ignored.
func (f *Filter) Tick(nowNs int64, out Sink) {
	target := divFloor(nowNs, wheelResNs)
	if !f.wheelStarted {
		f.wheelStarted = true
		f.wheelCursor = target
		return
	}
	if target < f.wheelCursor {
		return
	}
	f.scratch = f.scratch[:0]
	for len(f.heap) > 0 && f.states[f.heap[0]].deadlineNs <= nowNs {
		f.scratch = append(f.scratch, f.popMin())
	}
	f.wheelCursor = target
	for _, i := range f.scratch {
		f.closePending(i, out)
		st := &f.states[i]
		dl := st.deadlineNs
		fl := FlagMissing | f.coldFlags(dl)
		r := &f.rec
		r.Kind = KindMissing
		r.Series = st.id
		r.TFirstNs = dl
		r.TLastNs = dl
		r.EventNs = st.lastEventNs
		r.Value = math.NaN()
		r.Count = 0
		r.Sum = 0
		r.Min = math.NaN()
		r.Max = math.NaN()
		r.Sketch = Sketch{}
		r.Verdict = f.verdict(fl, ActionAnnotate, 0, lagMsOf(satSub(dl, st.lastEventNs)), st.rung)
		f.stats.Records++
		f.stats.MissingFired++
		out(r)
	}
}

// Flush closes every pending aggregate, in series registration order (SPEC.md 3.3).
func (f *Filter) Flush(out Sink) {
	for i := range f.states {
		f.closePending(int32(i), out)
	}
}

// RungOf reports the current rung of a series.
func (f *Filter) RungOf(id uint64) (Rung, bool) {
	i, ok := f.index[id]
	if !ok {
		return RungPass, false
	}
	return f.states[i].rung, true
}
