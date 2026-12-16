package core

import (
	"cmp"
	"math"
	"slices"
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

// RecordKind is the kind of an output record.
type RecordKind uint8

const (
	KindSample RecordKind = iota
	KindRun
	KindSummary
	KindMissing
)

var recordKindNames = [4]string{"sample", "run", "summary", "missing"}

func (k RecordKind) String() string { return recordKindNames[k&3] }

// RecordKindFromName parses a record kind.
func RecordKindFromName(s string) (RecordKind, bool) {
	for i, n := range recordKindNames {
		if n == s {
			return RecordKind(i), true
		}
	}
	return 0, false
}

// Record is a verdict plus the values it stands for (SPEC.md 5.3).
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
type Sink func(r *Record)

// Stats are counters the filter keeps about itself.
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
	min, max float64
	last     float64
	tFirst   int64
	tLast    int64
	eventLst int64
	flags    uint16
	lagMs    uint32
	rung     Rung
	sketch   Sketch
}

var nan = math.NaN()

func (a *agg) start(s *Sample, f uint16, lagMs uint32, r Rung) {
	*a = agg{}
	a.count = 1
	a.sum = s.Value
	a.min, a.max, a.last = s.Value, s.Value, s.Value
	a.tFirst, a.tLast = s.ArrivalNs, s.ArrivalNs
	a.eventLst = s.EventNs
	a.flags = f
	a.lagMs = lagMs
	a.rung = r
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
	a.eventLst = s.EventNs
	a.flags |= f
	if lagMs > a.lagMs {
		a.lagMs = lagMs
	}
	a.sketch.Add(v)
}

const (
	none       = math.MaxUint32
	wheelSlots = 1024
	wheelResNs = int64(100_000_000)
)

type seriesState struct {
	id         uint64
	cfg        SeriesConfig
	budget     uint32
	hasLast    bool
	lastEvent  int64
	hasSeq     bool
	lastSeq    uint64
	hasValue   bool
	lastValue  float64
	deadline   int64
	armed      bool
	wslot      uint32
	wprev      uint32
	wnext      uint32
	windowInit bool
	window     int64
	windowCnt  uint32
	rung       Rung
	sampleCtr  uint32
	pend       pending
	agg        agg
}

// Filter is the plausibility hot path. It is not safe for concurrent use.
type Filter struct {
	table       ThresholdTable
	maxSeries   int
	index       []uint32
	mask        int
	states      []seriesState
	wheel       []uint32
	wheelCursor int64
	wheelOn     bool
	scratch     []uint32
	globalWin   int64
	globalInit  bool
	globalCnt   uint32
	stats       Stats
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

// NewFilter creates a filter holding at most maxSeries series. All memory is allocated here.
func NewFilter(t ThresholdTable, maxSeries int) *Filter {
	if maxSeries < 0 {
		maxSeries = 0
	}
	if maxSeries > math.MaxUint32-1 {
		maxSeries = math.MaxUint32 - 1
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
		table:     t,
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

// SetTable replaces the threshold table and recomputes budgets.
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

func (f *Filter) findOrInsert(id uint64, cfg *SeriesConfig) (int, bool) {
	i := int(hashID(id)) & f.mask
	for {
		e := f.index[i]
		if e == none {
			break
		}
		if f.states[e].id == id {
			return int(e), true
		}
		i = (i + 1) & f.mask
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
		id: id, cfg: c, budget: f.table.Budget(&c),
		wslot: none, wprev: none, wnext: none,
		agg: agg{min: nan, max: nan, last: nan},
	})
	f.index[i] = uint32(idx)
	return idx, true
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

// Contains reports whether a series is tracked.
func (f *Filter) Contains(id uint64) bool {
	i := int(hashID(id)) & f.mask
	for {
		e := f.index[i]
		if e == none {
			return false
		}
		if f.states[e].id == id {
			return true
		}
		i = (i + 1) & f.mask
	}
}

func (f *Filter) coldFlags(t int64) uint16 {
	if f.table.ColdMode == ColdRequired && t > f.table.ColdValidUntilNs {
		return FlagUnchecked
	}
	return 0
}

func (f *Filter) verdict(fl uint16, a Action, suppressed, lagMs uint32, r Rung) Verdict {
	return Verdict{
		Confidence:       ComputeConfidence(fl, &f.table.Penalties),
		Action:           a,
		Flags:            fl,
		Suppressed:       suppressed,
		LagMs:            lagMs,
		FormatVersion:    FormatVersion,
		Rung:             r,
		ThresholdVersion: f.table.Version,
	}
}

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
	slot := uint32(floorMod(abs, wheelSlots))
	f.states[i].deadline = deadline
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
	s.wslot, s.wprev, s.wnext = slot, none, head
	f.wheel[slot] = uint32(i)
}

func (f *Filter) closePending(i int, out Sink) {
	st := &f.states[i]
	p := st.pend
	if p == pendNone {
		return
	}
	st.pend = pendNone
	a := &st.agg
	kind, action := KindSummary, ActionSample
	switch p {
	case pendRun:
		kind, action = KindRun, ActionDedup
	case pendSummary:
		action = ActionSummarise
	}
	fl := a.flags
	if a.count > 1 {
		fl |= FlagSummarised
	}
	r := Record{
		Kind: kind, Series: st.id, TFirstNs: a.tFirst, TLastNs: a.tLast, EventNs: a.eventLst,
		Value: a.last, Count: a.count, Sum: a.sum, Min: a.min, Max: a.max, Sketch: a.sketch,
		Verdict: f.verdict(fl, action, a.count-1, a.lagMs, a.rung),
	}
	f.stats.Records++
	out(&r)
}

func (f *Filter) emitSample(s *Sample, fl uint16, a Action, suppressed, lagMs uint32, r Rung, out Sink) {
	rec := Record{
		Kind: KindSample, Series: s.Series, TFirstNs: s.ArrivalNs, TLastNs: s.ArrivalNs,
		EventNs: s.EventNs, Value: s.Value, Count: 1, Sum: s.Value, Min: s.Value, Max: s.Value,
		Verdict: f.verdict(fl, a, suppressed, lagMs, r),
	}
	rec.Sketch.Add(s.Value)
	f.stats.Records++
	out(&rec)
}

// Observe judges one sample and emits zero or more records (SPEC.md section 5).
func (f *Filter) Observe(s *Sample, out Sink) {
	f.stats.Samples++
	windowNs := f.table.WindowNs
	if windowNs <= 0 {
		windowNs = 1
	}

	gw := floorDiv(s.ArrivalNs, windowNs)
	if !f.globalInit || gw > f.globalWin {
		f.globalInit = true
		f.globalWin = gw
		f.globalCnt = 0
	}
	f.globalCnt = satAdd32(f.globalCnt, 1)
	globalRapid := f.globalCnt > f.table.GlobalBudget

	lagNs := satSub(s.ArrivalNs, s.EventNs)
	lagMs := lagMsOf(lagNs)
	cold := f.coldFlags(s.ArrivalNs)

	i, ok := f.findOrInsert(s.Series, nil)
	if !ok {
		f.stats.OverCapSamples++
		fl := FlagUnchecked | cold
		rec := Record{
			Kind: KindSample, Series: s.Series, TFirstNs: s.ArrivalNs, TLastNs: s.ArrivalNs,
			EventNs: s.EventNs, Value: s.Value, Count: 1, Sum: s.Value, Min: s.Value, Max: s.Value,
			Verdict: f.verdict(fl, ActionAnnotate, 0, lagMs, RungPass),
		}
		f.stats.Records++
		out(&rec)
		return
	}

	table := &f.table
	st := &f.states[i]
	cfg := st.cfg
	fl := cold

	if lagNs > cfg.MaxLagNs {
		fl |= FlagDelayed
	}
	if lagNs < satNeg(cfg.MaxSkewNs) {
		fl |= FlagCorrupted
	}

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
		} else if st.hasValue && !ooo {
			d := v - st.lastValue
			if math.Abs(d) > cfg.MaxStep {
				fl |= FlagCorrupted
			}
		}
	}

	if st.hasLast && !ooo {
		gap := satSub(s.EventNs, st.lastEvent)
		if gap > satMul(table.InfrequentFactor, cfg.ExpectedIntervalNs) {
			fl |= FlagInfrequent
		}
	}

	w := floorDiv(s.ArrivalNs, windowNs)
	init, curW := st.windowInit, st.window
	if !init || w > curW {
		f.closePending(i, out)
		if init {
			elapsed := w - curW
			down := uint8(3)
			if elapsed <= 3 {
				down = uint8(elapsed)
			}
			r := uint8(0)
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
		st.windowCnt = 0
	}
	st.windowCnt = satAdd32(st.windowCnt, 1)
	tgt := targetRung(st.windowCnt, st.budget)
	if st.windowCnt > st.budget || globalRapid {
		fl |= FlagTooRapid
	}
	if tgt > st.rung {
		f.closePending(i, out)
		st.rung = tgt
		st.sampleCtr = 0
	}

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

	deadline := satAdd(s.ArrivalNs, satMul(table.MissingFactor, cfg.ExpectedIntervalNs))
	if !f.wheelOn {
		f.wheelOn = true
		f.wheelCursor = floorDiv(s.ArrivalNs, wheelResNs)
	}
	f.wheelArm(i, deadline)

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
			if st.pend == pendDropped {
				st.pend = pendNone
				ff = fl | st.agg.flags
				sup = st.agg.count
				lag = st.agg.lagMs
				if lagMs > lag {
					lag = lagMs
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

// Tick advances stream time to nowNs and emits `missing` records (SPEC.md section 6).
func (f *Filter) Tick(nowNs int64, out Sink) {
	target := floorDiv(nowNs, wheelResNs)
	if !f.wheelOn {
		f.wheelOn = true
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
		slot := floorMod(f.wheelCursor+k, wheelSlots)
		e := f.wheel[slot]
		for e != none {
			st := &f.states[e]
			next := st.wnext
			if st.armed && st.deadline <= nowNs {
				f.wheelUnlink(int(e))
				f.states[e].armed = false
				f.scratch = append(f.scratch, e)
			}
			e = next
		}
	}
	f.wheelCursor = target
	states := f.states
	slices.SortFunc(f.scratch, func(a, b uint32) int {
		x, y := &states[a], &states[b]
		if c := cmp.Compare(x.deadline, y.deadline); c != 0 {
			return c
		}
		return cmp.Compare(x.id, y.id)
	})
	for _, e := range f.scratch {
		i := int(e)
		f.closePending(i, out)
		st := &f.states[i]
		dl := st.deadline
		fl := FlagMissing | f.coldFlags(dl)
		r := Record{
			Kind: KindMissing, Series: st.id, TFirstNs: dl, TLastNs: dl, EventNs: st.lastEvent,
			Value: nan, Count: 0, Sum: 0, Min: nan, Max: nan,
			Verdict: f.verdict(fl, ActionAnnotate, 0, lagMsOf(satSub(dl, st.lastEvent)), st.rung),
		}
		f.stats.Records++
		f.stats.MissingFired++
		out(&r)
	}
	f.scratch = f.scratch[:0]
}

// Flush closes every pending aggregate, in series registration order.
func (f *Filter) Flush(out Sink) {
	for i := range f.states {
		f.closePending(i, out)
	}
}
