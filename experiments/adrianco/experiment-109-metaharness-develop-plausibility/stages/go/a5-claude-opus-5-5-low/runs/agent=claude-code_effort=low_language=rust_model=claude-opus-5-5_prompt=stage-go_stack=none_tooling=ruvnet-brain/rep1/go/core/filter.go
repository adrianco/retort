package core

import (
	"math"
	"sort"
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

// RecordKind of an output record.
type RecordKind uint8

const (
	KindSample RecordKind = iota
	KindRun
	KindSummary
	KindMissing
)

var recordKindNames = [4]string{"sample", "run", "summary", "missing"}

func (k RecordKind) String() string { return recordKindNames[k&3] }

// ParseRecordKind parses a record kind name.
func ParseRecordKind(s string) (RecordKind, bool) {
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

// Sink receives output records. The pointer is only valid during the call.
type Sink interface {
	Emit(r *Record)
}

// SinkFunc adapts a function to Sink.
type SinkFunc func(r *Record)

// Emit calls f.
func (f SinkFunc) Emit(r *Record) { f(r) }

// Stats the filter keeps about itself (ADR 7).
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
	count     uint32
	sum       float64
	min, max  float64
	last      float64
	tFirst    int64
	tLast     int64
	eventLast int64
	flags     uint16
	lagMs     uint32
	rung      Rung
	sketch    Sketch
}

func emptyAgg() agg {
	n := math.NaN()
	return agg{min: n, max: n, last: n}
}

func (a *agg) start(s *Sample, f uint16, lagMs uint32, rung Rung) {
	*a = emptyAgg()
	a.count = 1
	a.sum, a.min, a.max, a.last = s.Value, s.Value, s.Value, s.Value
	a.tFirst, a.tLast, a.eventLast = s.ArrivalNs, s.ArrivalNs, s.EventNs
	a.flags = f
	a.lagMs = lagMs
	a.rung = rung
	a.sketch.Add(s.Value)
}

func (a *agg) add(s *Sample, f uint16, lagMs uint32) {
	v := s.Value
	a.count = satAdd32(a.count)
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

// Filter is the plausibility hot path. All memory is allocated in NewFilter;
// Observe, Tick and Flush do not allocate.
type Filter struct {
	table        ThresholdTable
	maxSeries    int
	index        []uint32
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
	rec          Record // reused output record
	sorter       byDeadline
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

func hashID(id uint64) uint64 {
	x := id ^ (id >> 33)
	return x * 0x9E3779B97F4A7C15
}

func targetRung(count, budget uint32) Rung {
	b, c := uint64(budget), uint64(count)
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

// NewFilter creates a filter holding at most maxSeries series.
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
	size := 1
	for size < m*2 {
		size <<= 1
	}
	f := &Filter{
		table: table, maxSeries: maxSeries,
		index: make([]uint32, size), mask: size - 1,
		states:  make([]seriesState, 0, maxSeries),
		wheel:   make([]uint32, wheelSlots),
		scratch: make([]uint32, 0, maxSeries),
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

// SetTable replaces the threshold table; budgets are recomputed.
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
	i := int(hashID(id)) & f.mask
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
	i := int(hashID(id)) & f.mask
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
	f.states = append(f.states, seriesState{id: id, cfg: c, budget: f.table.Budget(&c),
		wslot: none, wprev: none, wnext: none, agg: emptyAgg()})
	f.index[i] = uint32(idx)
	return idx
}

// Register declares a series and its thresholds. Returns false if the table is full.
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
		return Unchecked
	}
	return 0
}

func (f *Filter) verdict(fl uint16, a Action, suppressed, lagMs uint32, r Rung) Verdict {
	return Verdict{Confidence: Confidence(fl, &f.table.Penalties), Action: a, Flags: fl,
		Suppressed: suppressed, LagMs: lagMs, FormatVersion: FormatVersion, Rung: r,
		ThresholdVersion: f.table.Version}
}

// ---- timer wheel ----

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
	s.wslot, s.wprev, s.wnext = none, none, none
}

func (f *Filter) wheelArm(i int, deadline int64) {
	abs := floorDiv(deadline, wheelResNs)
	if abs < f.wheelCursor {
		abs = f.wheelCursor
	}
	slot := uint32(remEuclid(abs, wheelSlots))
	s := &f.states[i]
	s.deadlineNs = deadline
	s.armed = true
	if s.wslot == slot {
		return
	}
	f.wheelUnlink(i)
	head := f.wheel[slot]
	if head != none {
		f.states[head].wprev = uint32(i)
	}
	s.wslot, s.wprev, s.wnext = slot, none, head
	f.wheel[slot] = uint32(i)
}

// ---- aggregates ----

func (f *Filter) closePending(i int, out Sink) {
	st := &f.states[i]
	p := st.pending
	if p == pendNone {
		return
	}
	st.pending = pendNone
	a := &st.agg
	kind, action := KindSummary, ActionSample
	switch p {
	case pendRun:
		kind, action = KindRun, ActionDedup
	case pendSummary:
		kind, action = KindSummary, ActionSummarise
	}
	fl := a.flags
	if a.count > 1 {
		fl |= Summarised
	}
	f.rec = Record{Kind: kind, Series: st.id, TFirstNs: a.tFirst, TLastNs: a.tLast, EventNs: a.eventLast,
		Value: a.last, Count: a.count, Sum: a.sum, Min: a.min, Max: a.max, Sketch: a.sketch,
		Verdict: f.verdict(fl, action, a.count-1, a.lagMs, a.rung)}
	f.stats.Records++
	out.Emit(&f.rec)
}

func (f *Filter) emitSample(s *Sample, fl uint16, a Action, suppressed, lagMs uint32, r Rung, sk Sketch, out Sink) {
	f.rec = Record{Kind: KindSample, Series: s.Series, TFirstNs: s.ArrivalNs, TLastNs: s.ArrivalNs,
		EventNs: s.EventNs, Value: s.Value, Count: 1, Sum: s.Value, Min: s.Value, Max: s.Value,
		Sketch: sk, Verdict: f.verdict(fl, a, suppressed, lagMs, r)}
	f.stats.Records++
	out.Emit(&f.rec)
}

// ---- entry points ----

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
	f.globalCount = satAdd32(f.globalCount)
	globalRapid := f.globalCount > f.table.GlobalBudget

	lagNs := satSub(s.ArrivalNs, s.EventNs)
	lagMs := lagMsOf(lagNs)
	cold := f.coldFlags(s.ArrivalNs)

	// 2. lookup; fail open beyond the cap
	i := f.findOrInsert(s.Series, nil)
	if i < 0 {
		f.stats.OverCapSamples++
		f.emitSample(s, Unchecked|cold, ActionAnnotate, 0, lagMs, RungPass, Sketch{}, out)
		return
	}

	table := &f.table
	st := &f.states[i]
	cfg := &st.cfg
	fl := cold

	// 3a. lag and skew
	if lagNs > cfg.MaxLagNs {
		fl |= Delayed
	}
	if lagNs < satNeg(cfg.MaxSkewNs) {
		fl |= Corrupted
	}

	// 3b. order
	ooo := false
	if s.HasSeq && st.hasSeq && s.Seq <= st.lastSeq {
		ooo = true
	}
	if st.hasLast && s.EventNs < st.lastEventNs {
		ooo = true
	}
	if ooo {
		fl |= OutOfOrder
	}

	// 3c. value
	v := s.Value
	valueOK := false
	switch {
	case math.IsNaN(v):
		fl |= Corrupted
	case math.IsInf(v, 0):
		fl |= Overflow
	case cfg.Kind == Counter && v < 0:
		fl |= Overflow
	case v < cfg.Min || v > cfg.Max:
		fl |= Corrupted
	default:
		valueOK = true
		if cfg.Kind == Counter {
			if st.hasValue && !ooo && v < st.lastValue {
				fl |= Overflow
			}
		} else if st.hasValue && !ooo && math.Abs(v-st.lastValue) > cfg.MaxStep {
			fl |= Corrupted
		}
	}

	// 3d. interval
	if st.hasLast && !ooo {
		gap := satSub(s.EventNs, st.lastEventNs)
		if gap > satMul(table.InfrequentFactor, cfg.ExpectedIntervalNs) {
			fl |= Infrequent
		}
	}

	// 3e. window and ladder
	w := floorDiv(s.ArrivalNs, windowNs)
	initd, curW := st.windowInit, st.window
	if !initd || w > curW {
		f.closePending(i, out)
		if initd {
			elapsed := w - curW
			var down uint8 = 3
			if elapsed <= 3 {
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
	st.windowCount = satAdd32(st.windowCount)
	tgt := targetRung(st.windowCount, st.budget)
	if st.windowCount > st.budget || globalRapid {
		fl |= TooRapid
	}
	if tgt > st.rung {
		f.closePending(i, out)
		st.rung = tgt
		st.sampleCtr = 0
	}

	// 4. state update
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

	// 5. deadline
	deadline := satAdd(s.ArrivalNs, satMul(table.MissingFactor, cfg.ExpectedIntervalNs))
	if !f.wheelStarted {
		f.wheelStarted = true
		f.wheelCursor = floorDiv(s.ArrivalNs, wheelResNs)
	}
	f.wheelArm(i, deadline)

	// 6. emit by rung
	switch rung {
	case RungPass:
		a := ActionPass
		if fl != 0 {
			a = ActionAnnotate
		}
		var sk Sketch
		sk.Add(v)
		f.emitSample(s, fl, a, 0, lagMs, rung, sk, out)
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
	case RungSample:
		keep := table.SampleKeep
		if keep == 0 {
			keep = 1
		}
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
				ff |= Summarised
			}
			var sk Sketch
			sk.Add(v)
			f.emitSample(s, ff, ActionSample, sup, lag, rung, sk, out)
		} else if st.pending == pendDropped {
			st.agg.add(s, fl, lagMs)
		} else {
			st.pending = pendDropped
			st.agg.start(s, fl, lagMs, rung)
		}
	}
}

type byDeadline struct {
	idx    []uint32
	states []seriesState
}

func (b *byDeadline) Len() int      { return len(b.idx) }
func (b *byDeadline) Swap(i, j int) { b.idx[i], b.idx[j] = b.idx[j], b.idx[i] }
func (b *byDeadline) Less(i, j int) bool {
	x, y := &b.states[b.idx[i]], &b.states[b.idx[j]]
	if x.deadlineNs != y.deadlineNs {
		return x.deadlineNs < y.deadlineNs
	}
	return x.id < y.id
}

// Tick advances stream time to nowNs and fires due staleness deadlines (SPEC.md section 6).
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
	if span > wheelSlots || span <= 0 {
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
				st.armed = false
				f.scratch = append(f.scratch, e)
			}
			e = next
		}
	}
	f.wheelCursor = target
	if len(f.scratch) > 1 {
		f.sorter.idx, f.sorter.states = f.scratch, f.states
		sort.Sort(&f.sorter)
	}
	for _, e := range f.scratch {
		i := int(e)
		f.closePending(i, out)
		st := &f.states[i]
		dl := st.deadlineNs
		fl := Missing | f.coldFlags(dl)
		n := math.NaN()
		f.rec = Record{Kind: KindMissing, Series: st.id, TFirstNs: dl, TLastNs: dl, EventNs: st.lastEventNs,
			Value: n, Count: 0, Sum: 0, Min: n, Max: n,
			Verdict: f.verdict(fl, ActionAnnotate, 0, lagMsOf(satSub(dl, st.lastEventNs)), st.rung)}
		f.stats.Records++
		f.stats.MissingFired++
		out.Emit(&f.rec)
	}
	f.scratch = f.scratch[:0]
}

// Flush closes every pending aggregate, in series registration order.
func (f *Filter) Flush(out Sink) {
	for i := range f.states {
		f.closePending(i, out)
	}
}
