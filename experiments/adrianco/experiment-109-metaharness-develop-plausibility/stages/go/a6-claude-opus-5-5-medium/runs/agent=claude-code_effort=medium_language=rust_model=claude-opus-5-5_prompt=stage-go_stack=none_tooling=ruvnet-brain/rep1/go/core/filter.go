package core

import "math"

// Sample is one input sample (SPEC.md 3.2).
type Sample struct {
	Series    uint64
	EventNs   int64
	ArrivalNs int64
	HasSeq    bool
	Seq       uint64
	Value     float64
}

// RecordKind is the kind of an output record.
type RecordKind uint8

const (
	KindSample RecordKind = iota
	KindRun
	KindSummary
	KindMissing
)

var recordKindNames = [4]string{"sample", "run", "summary", "missing"}

func (k RecordKind) String() string {
	if int(k) < len(recordKindNames) {
		return recordKindNames[k]
	}
	return "invalid"
}

// RecordKindFromName parses a record kind.
func RecordKindFromName(s string) (RecordKind, bool) {
	for i, n := range recordKindNames {
		if n == s {
			return RecordKind(i), true
		}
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

// Sink receives output records. The *Record is only valid during the call; copy it
// to keep it.
type Sink interface {
	Emit(r *Record)
}

// SinkFunc adapts a function to a Sink.
type SinkFunc func(r *Record)

// Emit calls f(r).
func (f SinkFunc) Emit(r *Record) { f(r) }

// Stats are counters the filter keeps about itself (ADR 7).
type Stats struct {
	Samples        uint64
	Records        uint64
	OverCapSamples uint64
	MissingFired   uint64
	Series         uint32
}

type pending uint8

const (
	pendNone pending = iota
	pendRun
	pendSummary
	pendDropped
)

type agg struct {
	count    uint32
	sum      float64
	min      float64
	max      float64
	last     float64
	tFirst   int64
	tLast    int64
	eventLst int64
	flags    uint16
	lagMs    uint32
	rung     Rung
	sketch   Sketch
}

func emptyAgg() agg {
	nan := math.NaN()
	return agg{min: nan, max: nan, last: nan}
}

func (a *agg) start(s *Sample, f uint16, lagMs uint32, rung Rung) {
	*a = emptyAgg()
	a.count = 1
	a.sum = s.Value
	a.min = s.Value
	a.max = s.Value
	a.last = s.Value
	a.tFirst = s.ArrivalNs
	a.tLast = s.ArrivalNs
	a.eventLst = s.EventNs
	a.flags = f
	a.lagMs = lagMs
	a.rung = rung
	a.sketch.Add(s.Value)
}

func (a *agg) add(s *Sample, f uint16, lagMs uint32) {
	v := s.Value
	a.count = satAddU32(a.count, 1)
	a.sum += v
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
	a.eventLst = s.EventNs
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
	lastEventNs int64
	hasSeq      bool
	lastSeq     uint64
	hasValue    bool
	lastValue   float64
	deadlineNs  int64
	armed       bool
	wslot       uint32
	wprev       uint32
	wnext       uint32
	windowInit  bool
	window      int64
	windowCount uint32
	rung        Rung
	sampleCtr   uint32
	pending     pending
	agg         agg
}

const (
	none       = math.MaxUint32
	wheelSlots = 1024
	wheelResNs = 100_000_000
)

func newSeriesState(id uint64, cfg SeriesConfig, budget uint32) seriesState {
	return seriesState{
		id: id, cfg: cfg, budget: budget,
		wslot: none, wprev: none, wnext: none,
		agg: emptyAgg(),
	}
}

// Filter is the plausibility hot path. It is not safe for concurrent use.
type Filter struct {
	table        ThresholdTable
	maxSeries    int
	index        []uint32 // open addressing, power-of-two size; none = empty
	mask         int
	states       []seriesState
	wheel        []uint32
	wheelCursor  int64
	wheelStarted bool
	scratch      []uint32
	globalWindow int64
	globalInit   bool
	globalCount  uint32
	stats        Stats
	rec          Record // reused output record; emitted by pointer
}

func lagMsOf(lagNs int64) uint32 {
	if lagNs <= 0 {
		return 0
	}
	ms := lagNs / 1_000_000
	if ms > math.MaxUint32 {
		return math.MaxUint32
	}
	return uint32(ms)
}

func hash(id uint64) uint64 {
	x := id ^ (id >> 33)
	return x * 0x9E3779B97F4A7C15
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

func nextPow2(n int) int {
	p := 1
	for p < n {
		p <<= 1
	}
	return p
}

// NewFilter creates a filter holding at most maxSeries series. All memory is
// allocated here.
func NewFilter(table ThresholdTable, maxSeries int) *Filter {
	if maxSeries > math.MaxUint32-1 {
		maxSeries = math.MaxUint32 - 1
	}
	if maxSeries < 0 {
		maxSeries = 0
	}
	m := maxSeries
	if m < 1 {
		m = 1
	}
	size := nextPow2(m * 2)
	f := &Filter{
		table:     table,
		maxSeries: maxSeries,
		index:     make([]uint32, size),
		mask:      size - 1,
		states:    make([]seriesState, 0, maxSeries),
		wheel:     make([]uint32, wheelSlots),
		scratch:   make([]uint32, 0, maxSeries),
	}
	for i := range f.index {
		f.index[i] = none
	}
	for i := range f.wheel {
		f.wheel[i] = none
	}
	return f
}

// Table returns the threshold table in force.
func (f *Filter) Table() ThresholdTable { return f.table }

// SetTable replaces the threshold table and recomputes every effective budget.
func (f *Filter) SetTable(t ThresholdTable) {
	f.table = t
	for i := range f.states {
		f.states[i].budget = f.table.Budget(&f.states[i].cfg)
	}
}

// Stats returns the filter's counters.
func (f *Filter) Stats() Stats {
	s := f.stats
	s.Series = uint32(len(f.states))
	return s
}

func (f *Filter) find(id uint64) int {
	i := int(hash(id)) & f.mask
	for {
		e := f.index[i]
		if e == none {
			return -1
		}
		if f.states[e].id == id {
			return int(e)
		}
		i = (i + 1) & f.mask
	}
}

func (f *Filter) findOrInsert(id uint64, cfg *SeriesConfig) int {
	i := int(hash(id)) & f.mask
	for {
		e := f.index[i]
		if e == none {
			break
		}
		if f.states[e].id == id {
			return int(e)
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
	idx := len(f.states)
	f.states = append(f.states, newSeriesState(id, c, f.table.Budget(&c)))
	f.index[i] = uint32(idx)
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

// ---- timer wheel ---------------------------------------------------------------------

func (f *Filter) wheelUnlink(i int) {
	s := &f.states[i]
	slot, prev, next := s.wslot, s.wprev, s.wnext
	if slot == none {
		return
	}
	if prev == none {
		f.wheel[slot] = next
	} else {
		f.states[prev].wnext = next
	}
	if next != none {
		f.states[next].wprev = prev
	}
	s = &f.states[i]
	s.wslot, s.wprev, s.wnext = none, none, none
}

func (f *Filter) wheelArm(i int, deadline int64) {
	abs := floorDiv(deadline, wheelResNs)
	if abs < f.wheelCursor {
		abs = f.wheelCursor
	}
	slot := uint32(remEuclid(abs, wheelSlots))
	f.states[i].deadlineNs = deadline
	f.states[i].armed = true
	if f.states[i].wslot == slot {
		return
	}
	f.wheelUnlink(i)
	head := f.wheel[slot]
	if head != none {
		f.states[head].wprev = uint32(i)
	}
	s := &f.states[i]
	s.wslot = slot
	s.wprev = none
	s.wnext = head
	f.wheel[slot] = uint32(i)
}

// ---- aggregates ----------------------------------------------------------------------

func (f *Filter) closePending(i int, out Sink) {
	st := &f.states[i]
	pend := st.pending
	if pend == pendNone {
		return
	}
	st.pending = pendNone
	a := &st.agg
	kind, action := KindSummary, ActionSample
	switch pend {
	case pendRun:
		kind, action = KindRun, ActionDedup
	case pendSummary:
		kind, action = KindSummary, ActionSummarise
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
	r.EventNs = a.eventLst
	r.Value = a.last
	r.Count = a.count
	r.Sum = a.sum
	r.Min = a.min
	r.Max = a.max
	r.Sketch = a.sketch
	r.Verdict = f.verdict(fl, action, a.count-1, a.lagMs, a.rung)
	f.stats.Records++
	out.Emit(r)
}

// ---- the three entry points ----------------------------------------------------------

// Observe judges one sample and emits zero or more records (SPEC.md section 5).
func (f *Filter) Observe(s *Sample, out Sink) {
	f.stats.Samples++
	windowNs := f.table.WindowNs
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
	globalRapid := f.globalCount > f.table.GlobalBudget

	lagNs := satSub(s.ArrivalNs, s.EventNs)
	lagMs := lagMsOf(lagNs)
	cold := f.coldFlags(s.ArrivalNs)

	// 2. series lookup; fail open beyond the cap
	i := f.findOrInsert(s.Series, nil)
	if i < 0 {
		f.stats.OverCapSamples++
		f.stats.Records++
		r := &f.rec
		*r = Record{
			Kind: KindSample, Series: s.Series,
			TFirstNs: s.ArrivalNs, TLastNs: s.ArrivalNs, EventNs: s.EventNs,
			Value: s.Value, Count: 1, Sum: s.Value, Min: s.Value, Max: s.Value,
			Verdict: f.verdict(FlagUnchecked|cold, ActionAnnotate, 0, lagMs, RungPass),
		}
		out.Emit(r)
		return
	}

	table := &f.table
	st := &f.states[i]
	cfg := &st.cfg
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

	// 3c. value (hazards 3 and 4)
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
		gap := satSub(s.EventNs, st.lastEventNs)
		if gap > satMul(table.InfrequentFactor, cfg.ExpectedIntervalNs) {
			fl |= FlagInfrequent
		}
	}
	expected := cfg.ExpectedIntervalNs

	// 3e. window and ladder (hazard 6, ADR 6)
	w := floorDiv(s.ArrivalNs, windowNs)
	init, curW := st.windowInit, st.window
	if !init || w > curW {
		f.closePending(i, out)
		st = &f.states[i]
		if init {
			elapsed := w - curW
			var down uint8
			if elapsed > 3 {
				down = 3
			} else {
				down = uint8(elapsed)
			}
			r := uint8(st.rung)
			if down >= r {
				r = 0
			} else {
				r -= down
			}
			if r != uint8(st.rung) {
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
		st = &f.states[i]
		st.rung = tgt
		st.sampleCtr = 0
	}

	// 4. update order/value state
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
	deadline := satAdd(s.ArrivalNs, satMul(table.MissingFactor, expected))
	if !f.wheelStarted {
		f.wheelStarted = true
		f.wheelCursor = floorDiv(s.ArrivalNs, wheelResNs)
	}
	f.wheelArm(i, deadline)

	// 6. emit according to rung
	switch rung {
	case RungPass:
		action := ActionPass
		if fl != 0 {
			action = ActionAnnotate
		}
		f.emitSample(s, fl, action, 0, lagMs, rung, out)
	case RungDedup:
		st = &f.states[i]
		if st.pending == pendRun && math.Float64bits(st.agg.last) == math.Float64bits(v) {
			st.agg.add(s, fl, lagMs)
		} else {
			f.closePending(i, out)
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
		keep := table.SampleKeep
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
			ff, sup, lag := fl, uint32(0), lagMs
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
			f.emitSample(s, ff, ActionSample, sup, lag, rung, out)
		} else if st.pending == pendDropped {
			st.agg.add(s, fl, lagMs)
		} else {
			st.pending = pendDropped
			st.agg.start(s, fl, lagMs, rung)
		}
	}
}

func (f *Filter) emitSample(s *Sample, fl uint16, action Action, suppressed, lagMs uint32, rung Rung, out Sink) {
	r := &f.rec
	*r = Record{
		Kind: KindSample, Series: s.Series,
		TFirstNs: s.ArrivalNs, TLastNs: s.ArrivalNs, EventNs: s.EventNs,
		Value: s.Value, Count: 1, Sum: s.Value, Min: s.Value, Max: s.Value,
		Verdict: f.verdict(fl, action, suppressed, lagMs, rung),
	}
	r.Sketch.Add(s.Value)
	f.stats.Records++
	out.Emit(r)
}

// scratchLess orders fired series by (deadline, series id).
func (f *Filter) scratchLess(a, b uint32) bool {
	sa, sb := &f.states[a], &f.states[b]
	if sa.deadlineNs != sb.deadlineNs {
		return sa.deadlineNs < sb.deadlineNs
	}
	return sa.id < sb.id
}

// sortScratch is an in-place heap sort (no allocation). Keys are unique.
func (f *Filter) sortScratch() {
	a := f.scratch
	n := len(a)
	sift := func(root, end int) {
		for {
			c := 2*root + 1
			if c >= end {
				return
			}
			if c+1 < end && f.scratchLess(a[c], a[c+1]) {
				c++
			}
			if !f.scratchLess(a[root], a[c]) {
				return
			}
			a[root], a[c] = a[c], a[root]
			root = c
		}
	}
	for i := n/2 - 1; i >= 0; i-- {
		sift(i, n)
	}
	for end := n - 1; end > 0; end-- {
		a[0], a[end] = a[end], a[0]
		sift(0, end)
	}
}

// Tick advances stream time to nowNs: every armed series whose deadline is <= nowNs
// closes its pending aggregate and emits one missing record, in ascending
// (deadline, series id) order. An earlier nowNs is ignored (SPEC.md section 6).
func (f *Filter) Tick(nowNs int64, out Sink) {
	target := floorDiv(nowNs, wheelResNs)
	if !f.wheelStarted {
		f.wheelStarted = true
		f.wheelCursor = target
		return
	}
	if target < f.wheelCursor {
		return
	}
	span := target - f.wheelCursor + 1
	if span > wheelSlots {
		span = wheelSlots
	}
	f.scratch = f.scratch[:0]
	for k := int64(0); k < span; k++ {
		slot := remEuclid(f.wheelCursor+k, wheelSlots)
		e := f.wheel[slot]
		for e != none {
			st := &f.states[e]
			next := st.wnext
			if st.armed && st.deadlineNs <= nowNs {
				f.wheelUnlink(int(e))
				f.states[e].armed = false
				f.scratch = append(f.scratch, e)
			}
			e = next
		}
	}
	f.wheelCursor = target
	f.sortScratch()
	for k := 0; k < len(f.scratch); k++ {
		i := int(f.scratch[k])
		f.closePending(i, out)
		st := &f.states[i]
		dl := st.deadlineNs
		fl := FlagMissing | f.coldFlags(dl)
		nan := math.NaN()
		r := &f.rec
		*r = Record{
			Kind: KindMissing, Series: st.id,
			TFirstNs: dl, TLastNs: dl, EventNs: st.lastEventNs,
			Value: nan, Count: 0, Sum: 0, Min: nan, Max: nan,
			Verdict: f.verdict(fl, ActionAnnotate, 0, lagMsOf(satSub(dl, st.lastEventNs)), st.rung),
		}
		f.stats.Records++
		f.stats.MissingFired++
		out.Emit(r)
	}
	f.scratch = f.scratch[:0]
}

// Flush closes every pending aggregate, in series registration order.
func (f *Filter) Flush(out Sink) {
	for i := range f.states {
		f.closePending(i, out)
	}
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
