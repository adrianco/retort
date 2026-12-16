package core

import (
	"math"
	"sort"
)

// Sample is one input sample.
type Sample struct {
	Series    uint64
	EventNs   int64
	ArrivalNs int64
	HasSeq    bool
	Seq       uint64
	Value     float64
}

type RecordKind uint8

const (
	KindSample RecordKind = iota
	KindRun
	KindSummary
	KindMissing
)

var kindNames = [4]string{"sample", "run", "summary", "missing"}

func (k RecordKind) String() string { return kindNames[k] }

func RecordKindFromName(s string) (RecordKind, bool) {
	for i, n := range kindNames {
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
	Min, Max float64
	Sketch   Sketch
	Verdict  Verdict
}

// Sink receives output records. The pointer is only valid during the call.
type Sink func(*Record)

// Stats are counters the filter keeps about itself (ADR 7).
type Stats struct {
	Samples, Records, OverCapSamples, MissingFired uint64
	Series                                         uint32
}

type pending uint8

const (
	pendNone pending = iota
	pendRun
	pendSummary
	pendDropped
)

type agg struct {
	count         uint32
	sum, min, max float64
	last          float64
	tFirst, tLast int64
	eventLast     int64
	flags         uint16
	lagMs         uint32
	rung          Rung
	sketch        Sketch
}

func (a *agg) start(s *Sample, f uint16, lagMs uint32, r Rung) {
	*a = agg{count: 1, sum: s.Value, min: s.Value, max: s.Value, last: s.Value,
		tFirst: s.ArrivalNs, tLast: s.ArrivalNs, eventLast: s.EventNs, flags: f, lagMs: lagMs, rung: r}
	a.sketch.Add(s.Value)
}

func (a *agg) add(s *Sample, f uint16, lagMs uint32) {
	v := s.Value
	a.count = satAdd32(a.count, 1)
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

type series struct {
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
	windowInit  bool
	window      int64
	windowCount uint32
	rung        Rung
	sampleCtr   uint32
	pend        pending
	agg         agg
}

const wheelResNs = 100_000_000

// Filter is the plausibility hot path.
type Filter struct {
	table        Table
	maxSeries    int
	index        map[uint64]int
	states       []series
	tickCursor   int64
	tickStarted  bool
	scratch      []int
	globalWindow int64
	globalInit   bool
	globalCount  uint32
	stats        Stats
	rec          Record // reused for every emission: no per-sample allocation
}

// NewFilter creates a filter holding at most maxSeries series.
func NewFilter(t Table, maxSeries int) *Filter {
	if maxSeries < 0 {
		maxSeries = 0
	}
	return &Filter{table: t, maxSeries: maxSeries, index: make(map[uint64]int)}
}

func (f *Filter) Table() Table { return f.table }

// SetTable replaces the threshold table; effective budgets are recomputed.
func (f *Filter) SetTable(t Table) {
	f.table = t
	for i := range f.states {
		f.states[i].budget = t.EffectiveBudget(&f.states[i].cfg)
	}
}

func (f *Filter) Stats() Stats {
	s := f.stats
	s.Series = uint32(len(f.states))
	return s
}

func (f *Filter) findOrInsert(id uint64, cfg *SeriesConfig) int {
	if i, ok := f.index[id]; ok {
		return i
	}
	if len(f.states) >= f.maxSeries {
		return -1
	}
	c := f.table.DefaultSeriesCfg
	if cfg != nil {
		c = *cfg
	}
	f.states = append(f.states, series{id: id, cfg: c, budget: f.table.EffectiveBudget(&c)})
	f.index[id] = len(f.states) - 1
	return len(f.states) - 1
}

// Register declares a series; it returns false if the table is full.
func (f *Filter) Register(id uint64, cfg SeriesConfig) bool {
	i := f.findOrInsert(id, &cfg)
	if i < 0 {
		return false
	}
	f.states[i].cfg = cfg
	f.states[i].budget = f.table.EffectiveBudget(&cfg)
	return true
}

// Contains reports whether the series is tracked.
func (f *Filter) Contains(id uint64) bool { _, ok := f.index[id]; return ok }

// RungOf returns the current rung of a tracked series.
func (f *Filter) RungOf(id uint64) (Rung, bool) {
	i, ok := f.index[id]
	if !ok {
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

func (f *Filter) verdict(fl uint16, a Action, suppressed, lagMs uint32, r Rung) Verdict {
	return Verdict{Confidence: Confidence(fl, &f.table.Penalties), Action: a, Flags: fl, Suppressed: suppressed,
		LagMs: lagMs, FormatVersion: FormatVersion, Rung: r, ThresholdVersion: f.table.Version}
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

func (f *Filter) closePending(i int, out Sink) {
	st := &f.states[i]
	p := st.pend
	if p == pendNone {
		return
	}
	st.pend = pendNone
	a := &st.agg
	var kind RecordKind
	var action Action
	switch p {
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
	f.rec = Record{Kind: kind, Series: st.id, TFirstNs: a.tFirst, TLastNs: a.tLast, EventNs: a.eventLast,
		Value: a.last, Count: a.count, Sum: a.sum, Min: a.min, Max: a.max, Sketch: a.sketch,
		Verdict: f.verdict(fl, action, a.count-1, a.lagMs, a.rung)}
	f.stats.Records++
	out(&f.rec)
}

func (f *Filter) emitSample(s *Sample, fl uint16, a Action, suppressed, lagMs uint32, r Rung, out Sink) {
	f.rec = Record{Kind: KindSample, Series: s.Series, TFirstNs: s.ArrivalNs, TLastNs: s.ArrivalNs,
		EventNs: s.EventNs, Value: s.Value, Count: 1, Sum: s.Value, Min: s.Value, Max: s.Value,
		Verdict: f.verdict(fl, a, suppressed, lagMs, r)}
	f.rec.Sketch.Add(s.Value)
	f.stats.Records++
	out(&f.rec)
}

// Observe judges one sample and emits zero or more records (SPEC.md section 5).
func (f *Filter) Observe(s *Sample, out Sink) {
	f.stats.Samples++
	t := &f.table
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
	f.globalCount = satAdd32(f.globalCount, 1)
	globalRapid := f.globalCount > t.GlobalBudget

	lagNs := satSub(s.ArrivalNs, s.EventNs)
	lagMs := lagMsOf(lagNs)
	cold := f.coldFlags(s.ArrivalNs)

	// 2. lookup; fail open beyond the cap
	i := f.findOrInsert(s.Series, nil)
	if i < 0 {
		f.stats.OverCapSamples++
		f.stats.Records++
		fl := FlagUnchecked | cold
		f.rec = Record{Kind: KindSample, Series: s.Series, TFirstNs: s.ArrivalNs, TLastNs: s.ArrivalNs,
			EventNs: s.EventNs, Value: s.Value, Count: 1, Sum: s.Value, Min: s.Value, Max: s.Value,
			Verdict: f.verdict(fl, ActionAnnotate, 0, lagMs, RungPass)}
		out(&f.rec)
		return
	}

	st := &f.states[i]
	cfg := st.cfg
	fl := cold

	// 3a. lag and skew
	if lagNs > cfg.MaxLagNs {
		fl |= FlagDelayed
	}
	if lagNs < satNeg(cfg.MaxSkewNs) {
		fl |= FlagCorrupted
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
		fl |= FlagOutOfOrder
	}

	// 3c. value
	v := s.Value
	valueOK := false
	switch {
	case math.IsNaN(v):
		fl |= FlagCorrupted
	case math.IsInf(v, 0):
		fl |= FlagOverflow
	case cfg.Kind == Counter && v < 0:
		fl |= FlagOverflow
	case v < cfg.Min || v > cfg.Max:
		fl |= FlagCorrupted
	default:
		valueOK = true
		if cfg.Kind == Counter {
			if st.hasValue && !ooo && v < st.lastValue {
				fl |= FlagOverflow
			}
		} else if st.hasValue && !ooo && math.Abs(v-st.lastValue) > cfg.MaxStep {
			fl |= FlagCorrupted
		}
	}

	// 3d. interval
	if st.hasLast && !ooo {
		gap := satSub(s.EventNs, st.lastEventNs)
		if gap > satMul(t.InfrequentFactor, cfg.ExpectedIntervalNs) {
			fl |= FlagInfrequent
		}
	}

	// 3e. window and ladder
	w := floorDiv(s.ArrivalNs, windowNs)
	if !st.windowInit || w > st.window {
		f.closePending(i, out)
		if st.windowInit {
			elapsed := w - st.window
			down := uint8(3)
			if elapsed <= 3 {
				down = uint8(elapsed)
			}
			var r uint8
			if uint8(st.rung) > down {
				r = uint8(st.rung) - down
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
	st.windowCount = satAdd32(st.windowCount, 1)
	tgt := targetRung(st.windowCount, st.budget)
	if st.windowCount > st.budget || globalRapid {
		fl |= FlagTooRapid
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
	st.deadlineNs = satAdd(s.ArrivalNs, satMul(t.MissingFactor, cfg.ExpectedIntervalNs))
	st.armed = true
	if !f.tickStarted {
		f.tickStarted = true
		f.tickCursor = floorDiv(s.ArrivalNs, wheelResNs)
	}

	// 6. emit by rung
	switch rung {
	case RungPass:
		a := ActionPass
		if fl != 0 {
			a = ActionAnnotate
		}
		f.emitSample(s, fl, a, 0, lagMs, rung, out)
	case RungDedup:
		if st.pend == pendRun && math.Float64bits(st.agg.last) == math.Float64bits(v) {
			st.agg.add(s, fl, lagMs)
		} else {
			f.closePending(i, out)
			st.pend = pendRun
			st.agg.start(s, fl, lagMs, rung)
		}
	case RungSummarise:
		if st.pend == pendSummary {
			st.agg.add(s, fl, lagMs)
		} else {
			st.pend = pendSummary
			st.agg.start(s, fl, lagMs, rung)
		}
	case RungSample:
		keep := t.SampleKeep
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
			if st.pend == pendDropped {
				st.pend = pendNone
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
		} else if st.pend == pendDropped {
			st.agg.add(s, fl, lagMs)
		} else {
			st.pend = pendDropped
			st.agg.start(s, fl, lagMs, rung)
		}
	}
}

// Tick advances stream time to nowNs: every armed series whose deadline is <= nowNs closes
// its pending aggregate and emits one missing record, in ascending (deadline, series id) order.
func (f *Filter) Tick(nowNs int64, out Sink) {
	target := floorDiv(nowNs, wheelResNs)
	if !f.tickStarted {
		f.tickStarted = true
		f.tickCursor = target
		return
	}
	if target < f.tickCursor {
		return
	}
	f.tickCursor = target
	f.scratch = f.scratch[:0]
	for i := range f.states {
		st := &f.states[i]
		if st.armed && st.deadlineNs <= nowNs {
			st.armed = false
			f.scratch = append(f.scratch, i)
		}
	}
	states := f.states
	sort.Slice(f.scratch, func(a, b int) bool {
		x, y := &states[f.scratch[a]], &states[f.scratch[b]]
		if x.deadlineNs != y.deadlineNs {
			return x.deadlineNs < y.deadlineNs
		}
		return x.id < y.id
	})
	for _, i := range f.scratch {
		f.closePending(i, out)
		st := &f.states[i]
		dl := st.deadlineNs
		fl := FlagMissing | f.coldFlags(dl)
		f.rec = Record{Kind: KindMissing, Series: st.id, TFirstNs: dl, TLastNs: dl, EventNs: st.lastEventNs,
			Value: math.NaN(), Min: math.NaN(), Max: math.NaN(),
			Verdict: f.verdict(fl, ActionAnnotate, 0, lagMsOf(satSub(dl, st.lastEventNs)), st.rung)}
		f.stats.Records++
		f.stats.MissingFired++
		out(&f.rec)
	}
}

// Flush closes every pending aggregate in series registration order.
func (f *Filter) Flush(out Sink) {
	for i := range f.states {
		f.closePending(i, out)
	}
}
