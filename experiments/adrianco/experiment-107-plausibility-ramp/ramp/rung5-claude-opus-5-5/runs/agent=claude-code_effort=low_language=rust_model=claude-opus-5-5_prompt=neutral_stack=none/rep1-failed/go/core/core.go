// Package core is the native Go port of the plausibility hot path. It must
// produce verdicts identical to the Rust reference (crates/plausibility-core);
// see SPEC.md. No dependencies, no allocation per sample.
package core

import "math"

// Flag bits (SPEC.md §1).
const (
	Missing      uint16 = 1 << 0
	Zeroed       uint16 = 1 << 1
	Overflow     uint16 = 1 << 2
	Corrupted    uint16 = 1 << 3
	OutOfOrder   uint16 = 1 << 4
	TooRapid     uint16 = 1 << 5
	Infrequent   uint16 = 1 << 6
	Delayed      uint16 = 1 << 7
	Coordination uint16 = 1 << 8
	Degradation  uint16 = 1 << 9
	Unchecked    uint16 = 1 << 10
	Summarised   uint16 = 1 << 11
	ColdMask            = Zeroed | Corrupted | Coordination | Degradation
	AllFlags     uint16 = 0x0FFF
)

var penalty = [12]uint32{255, 160, 160, 200, 80, 40, 60, 60, 100, 60, 100, 0}

// FlagNames indexed by bit.
var FlagNames = [12]string{"missing", "zeroed", "overflow", "corrupted", "out_of_order", "too_rapid", "infrequent", "delayed", "coordination", "degradation", "unchecked", "summarised"}

// Confidence is 255 minus the saturating sum of penalties.
func Confidence(f uint16) uint8 {
	var t uint32
	for i := 0; i < 12; i++ {
		if f&(1<<i) != 0 {
			t += penalty[i]
		}
	}
	if t >= 255 {
		return 0
	}
	return uint8(255 - t)
}

type Action uint8

const (
	ActPass Action = iota
	ActAnnotate
	ActDedup
	ActSummarise
	ActSample
)

var actionNames = [5]string{"pass", "annotate", "dedup", "summarise", "sample"}

func (a Action) String() string { return actionNames[a] }

type Rung uint8

const (
	RungPass Rung = iota
	RungDedup
	RungSummarise
	RungSample
)

var rungNames = [4]string{"pass", "dedup", "summarise", "sample"}

func (r Rung) String() string { return rungNames[r] }

// LadderTarget returns the rung for window count c against budget b.
func LadderTarget(c, b uint32) Rung {
	cc, bb := uint64(c), uint64(b)
	switch {
	case cc <= bb:
		return RungPass
	case cc <= 4*bb:
		return RungDedup
	case cc <= 16*bb:
		return RungSummarise
	}
	return RungSample
}

const FormatVersion uint8 = 1

// Verdict is the 16-byte record of ADR 2.
type Verdict struct {
	Confidence       uint8
	Action           Action
	Flags            uint16
	Suppressed       uint32
	LagMs            uint32
	FormatVersion    uint8
	Rung             Rung
	ThresholdVersion uint16
}

// Bytes encodes the verdict little-endian.
func (v Verdict) Bytes() [16]byte {
	var b [16]byte
	b[0] = v.Confidence
	b[1] = uint8(v.Action)
	b[2], b[3] = byte(v.Flags), byte(v.Flags>>8)
	for i := 0; i < 4; i++ {
		b[4+i] = byte(v.Suppressed >> (8 * i))
		b[8+i] = byte(v.LagMs >> (8 * i))
	}
	b[12] = v.FormatVersion
	b[13] = uint8(v.Rung)
	b[14], b[15] = byte(v.ThresholdVersion), byte(v.ThresholdVersion>>8)
	return b
}

// ParseVerdict decodes; ok is false for unknown versions or reserved bits.
func ParseVerdict(b [16]byte) (Verdict, bool) {
	f := uint16(b[2]) | uint16(b[3])<<8
	if b[12] != FormatVersion || f&^AllFlags != 0 || b[13] > 3 || b[1] > 4 {
		return Verdict{}, false
	}
	u32 := func(o int) uint32 { return uint32(b[o]) | uint32(b[o+1])<<8 | uint32(b[o+2])<<16 | uint32(b[o+3])<<24 }
	return Verdict{b[0], Action(b[1]), f, u32(4), u32(8), b[12], Rung(b[13]), uint16(b[14]) | uint16(b[15])<<8}, true
}

type Kind uint8

const (
	KindSample Kind = iota
	KindRun
	KindSummary
	KindDropped
	KindMissing
)

var kindNames = [5]string{"sample", "run", "summary", "dropped", "missing"}

func (k Kind) String() string { return kindNames[k] }

// Output is one output record.
type Output struct {
	Series                  uint64
	Kind                    Kind
	TimeNs, FirstNs, LastNs int64
	Value                   float64
	Count                   uint32
	Sum, Min, Max           float64
	Verdict                 Verdict
}

type SeriesConfig struct {
	IntervalNs, MaxLagNs int64
	Min, Max, MaxStep    float64
	Counter              bool
	Budget               uint32
}

func DefaultSeriesConfig() SeriesConfig {
	return SeriesConfig{IntervalNs: 1_000_000_000, MaxLagNs: 2_000_000_000, Min: -1e300, Max: 1e300, MaxStep: 0, Counter: false, Budget: 10}
}

type Params struct {
	WindowNs         int64
	GlobalBudget     uint32
	MaxSeries        uint32
	SampleKeep       uint32
	StaleFactor      uint32
	InfrequentFactor uint32
	ColdEnabled      bool
	Default          SeriesConfig
}

func DefaultParams() Params {
	return Params{WindowNs: 1_000_000_000, GlobalBudget: 100_000, MaxSeries: 4096, SampleKeep: 4, StaleFactor: 3, InfrequentFactor: 2, Default: DefaultSeriesConfig()}
}

type Sample struct {
	Series             uint64
	EventNs, ArrivalNs int64
	Seq                uint64
	Value              float64
}

type aggKind uint8

const (
	aggNone aggKind = iota
	aggRun
	aggSummary
	aggDropped
)

type agg struct {
	kind                aggKind
	firstNs, lastNs     int64
	count               uint32
	sum, min, max, last float64
	flags               uint16
	lagMs               uint32
	rung                Rung
	window              int64
}

type series struct {
	id                         uint64
	cfg                        SeriesConfig
	hasLast                    bool
	lastEventNs, lastArrivalNs int64
	lastSeq                    uint64
	lastValue                  float64
	missingReported            bool
	windowIdx                  int64
	windowCount                uint32
	rung                       Rung
	sampleCtr                  uint32
	agg                        agg
	coldFlags                  uint16
	coldValidUntilNs           int64
	coldSet                    bool
}

// Sink receives output records. It must not retain the pointer.
type Sink func(*Output)

// Filter is the hot-path state machine. Not safe for concurrent use.
type Filter struct {
	p               Params
	series          []series
	index           []uint32
	globalWindowIdx int64
	globalCount     uint32
	globalStarted   bool
	thresholdVer    uint16
	out             Output // scratch record passed to sinks (no allocation)
	overflowSeries  uint64
}

const empty = math.MaxUint32

func mix(id uint64) uint64 {
	z := id + 0x9E3779B97F4A7C15
	z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9
	z = (z ^ (z >> 27)) * 0x94D049BB133111EB
	return z ^ (z >> 31)
}

func nextPow2(n int) int {
	p := 1
	for p < n {
		p <<= 1
	}
	return p
}

func New(p Params) *Filter {
	slots := nextPow2(int(p.MaxSeries) * 2)
	if slots < 2 {
		slots = 2
	}
	idx := make([]uint32, slots)
	for i := range idx {
		idx[i] = empty
	}
	return &Filter{p: p, series: make([]series, 0, p.MaxSeries), index: idx}
}

func (f *Filter) Params() Params         { return f.p }
func (f *Filter) SeriesCount() int       { return len(f.series) }
func (f *Filter) OverflowSeries() uint64 { return f.overflowSeries }

func (f *Filter) findOrInsert(id uint64) int {
	mask := uint64(len(f.index) - 1)
	s := mix(id) & mask
	for {
		v := f.index[s]
		if v == empty {
			if len(f.series) >= int(f.p.MaxSeries) {
				return -1
			}
			n := len(f.series)
			f.series = append(f.series, series{id: id, cfg: f.p.Default, lastValue: math.NaN()})
			f.index[s] = uint32(n)
			return n
		}
		if f.series[v].id == id {
			return int(v)
		}
		s = (s + 1) & mask
	}
}

// Configure sets a series' config; false if the table is full.
func (f *Filter) Configure(id uint64, c SeriesConfig) bool {
	i := f.findOrInsert(id)
	if i < 0 {
		return false
	}
	f.series[i].cfg = c
	return true
}

// SetCold applies a cold-path threshold-table entry.
func (f *Filter) SetCold(id uint64, flags uint16, validUntil int64, version uint16) bool {
	f.thresholdVer = version
	i := f.findOrInsert(id)
	if i < 0 {
		return false
	}
	s := &f.series[i]
	s.coldFlags, s.coldValidUntilNs, s.coldSet = flags&ColdMask, validUntil, true
	return true
}

func satAdd(a, b int64) int64 {
	c := a + b
	if (c > a) == (b > 0) {
		return c
	}
	if b > 0 {
		return math.MaxInt64
	}
	return math.MinInt64
}

func satSub(a, b int64) int64 {
	c := a - b
	if (c < a) == (b > 0) {
		return c
	}
	if b > 0 {
		return math.MinInt64
	}
	return math.MaxInt64
}

func satMul(a, b int64) int64 {
	if a == 0 || b == 0 {
		return 0
	}
	c := a * b
	if c/b == a && !(a == -1 && b == math.MinInt64) && !(b == -1 && a == math.MinInt64) {
		return c
	}
	if (a > 0) == (b > 0) {
		return math.MaxInt64
	}
	return math.MinInt64
}

func satAddU32(a, b uint32) uint32 {
	if c := a + b; c >= a {
		return c
	}
	return math.MaxUint32
}

func floorDiv(a, b int64) int64 {
	q := a / b
	if (a%b != 0) && ((a < 0) != (b < 0)) {
		q--
	}
	return q
}

// LagMs converts a lag in ns to ms clamped to [0, MaxUint32].
func LagMs(lag int64) uint32 {
	if lag <= 0 {
		return 0
	}
	m := lag / 1_000_000
	if m > math.MaxUint32 {
		return math.MaxUint32
	}
	return uint32(m)
}

func (f *Filter) verdict(fl uint16, a Action, supp, lag uint32, r Rung) Verdict {
	return Verdict{Confidence(fl), a, fl, supp, lag, FormatVersion, r, f.thresholdVer}
}

func (f *Filter) closeAgg(i int, sink Sink) {
	s := &f.series[i]
	a := s.agg
	var k Kind
	var act Action
	switch a.kind {
	case aggNone:
		return
	case aggRun:
		k, act = KindRun, ActDedup
	case aggSummary:
		k, act = KindSummary, ActSummarise
	default:
		k, act = KindDropped, ActSample
	}
	supp := uint32(0)
	if a.count > 0 {
		supp = a.count - 1
	}
	f.out = Output{s.id, k, a.lastNs, a.firstNs, a.lastNs, a.last, a.count, a.sum, a.min, a.max, f.verdict(a.flags|Summarised, act, supp, a.lagMs, a.rung)}
	s.agg = agg{}
	sink(&f.out)
}

func openAgg(s *series, k aggKind, a int64, v float64, fl uint16, lag uint32) {
	s.agg = agg{k, a, a, 1, v, v, v, v, fl, lag, s.rung, s.windowIdx}
}

func absorb(s *series, a int64, v float64, fl uint16, lag uint32) {
	g := &s.agg
	g.count = satAddU32(g.count, 1)
	g.sum = g.sum + v
	if v < g.min || g.min != g.min {
		g.min = v
	}
	if v > g.max || g.max != g.max {
		g.max = v
	}
	g.last = v
	g.lastNs = a
	g.flags |= fl
	if lag > g.lagMs {
		g.lagMs = lag
	}
}

func isFinite(v float64) bool { return !math.IsNaN(v) && !math.IsInf(v, 0) }

// Observe judges one sample, passing output records to sink.
func (f *Filter) Observe(smp *Sample, sink Sink) {
	e, a, q, v := smp.EventNs, smp.ArrivalNs, smp.Seq, smp.Value
	lagNs := satSub(a, e)
	lag := LagMs(lagNs)
	i := f.findOrInsert(smp.Series)
	if i < 0 {
		f.overflowSeries++
		fl := Unchecked
		if lagNs > f.p.Default.MaxLagNs {
			fl |= Delayed
		}
		f.out = Output{smp.Series, KindSample, a, a, a, v, 1, v, v, v, f.verdict(fl, ActAnnotate, 0, lag, RungPass)}
		sink(&f.out)
		return
	}
	p := &f.p
	var fl uint16
	s := &f.series[i]
	c := &s.cfg
	if lagNs > c.MaxLagNs {
		fl |= Delayed
	}
	ooo := false
	if s.hasLast && (e < s.lastEventNs || (q != 0 && s.lastSeq != 0 && q <= s.lastSeq)) {
		ooo = true
		fl |= OutOfOrder
	}
	if s.hasLast && !ooo {
		if satSub(e, s.lastEventNs) > satMul(c.IntervalNs, int64(p.InfrequentFactor)) {
			fl |= Infrequent
		}
	}
	if math.IsNaN(v) {
		fl |= Corrupted
	} else if math.IsInf(v, 0) {
		fl |= Overflow
	} else {
		if v < c.Min || v > c.Max {
			fl |= Corrupted
		}
		lvOK := s.hasLast && isFinite(s.lastValue)
		if c.Counter && lvOK && v < s.lastValue {
			fl |= Overflow
		}
		if c.MaxStep > 0 && lvOK && !ooo {
			d := v - s.lastValue
			if math.Abs(d) > c.MaxStep {
				fl |= Corrupted
			}
		}
	}
	w := floorDiv(a, p.WindowNs)
	if !s.hasLast {
		s.windowIdx, s.rung, s.windowCount = w, RungPass, 0
	} else if w > s.windowIdx {
		f.closeAgg(i, sink)
		elapsed := satSub(w, s.windowIdx)
		r := int64(s.rung)
		if elapsed < r {
			r -= elapsed
		} else {
			r = 0
		}
		s.rung = Rung(r)
		s.windowCount = 0
		s.windowIdx = w
	}
	s.windowCount = satAddU32(s.windowCount, 1)
	if !f.globalStarted || w > f.globalWindowIdx {
		f.globalStarted, f.globalWindowIdx, f.globalCount = true, w, 0
	}
	f.globalCount = satAddU32(f.globalCount, 1)
	if s.windowCount > c.Budget || f.globalCount > p.GlobalBudget {
		fl |= TooRapid
	}
	if t := LadderTarget(s.windowCount, c.Budget); t > s.rung {
		f.closeAgg(i, sink)
		s.rung = t
		if t == RungSample {
			s.sampleCtr = 0
		}
	}
	if p.ColdEnabled {
		if s.coldSet && a <= s.coldValidUntilNs {
			fl |= s.coldFlags & ColdMask
		} else {
			fl |= Unchecked
		}
	}
	s.missingReported = false
	if q > s.lastSeq {
		s.lastSeq = q
	}
	if !s.hasLast || e > s.lastEventNs {
		s.lastEventNs = e
	}
	if !s.hasLast || a > s.lastArrivalNs {
		s.lastArrivalNs = a
	}
	if !ooo && isFinite(v) {
		s.lastValue = v
	}
	s.hasLast = true
	switch s.rung {
	case RungPass:
		act := ActPass
		if fl != 0 {
			act = ActAnnotate
		}
		f.out = Output{s.id, KindSample, a, a, a, v, 1, v, v, v, f.verdict(fl, act, 0, lag, s.rung)}
		sink(&f.out)
	case RungDedup:
		if s.agg.kind == aggRun && math.Float64bits(s.agg.last) == math.Float64bits(v) {
			absorb(s, a, v, fl, lag)
		} else {
			f.closeAgg(i, sink)
			openAgg(s, aggRun, a, v, fl, lag)
		}
	case RungSummarise:
		if s.agg.kind == aggSummary {
			absorb(s, a, v, fl, lag)
		} else {
			f.closeAgg(i, sink)
			openAgg(s, aggSummary, a, v, fl, lag)
		}
	default:
		k := s.sampleCtr
		s.sampleCtr = k + 1
		keep := p.SampleKeep
		if keep == 0 {
			keep = 1
		}
		if k%keep == 0 {
			ff, supp := fl, uint32(0)
			if s.agg.kind == aggDropped {
				ff |= s.agg.flags | Summarised
				supp = s.agg.count
				s.agg = agg{}
			} else {
				f.closeAgg(i, sink)
			}
			f.out = Output{s.id, KindSample, a, a, a, v, 1, v, v, v, f.verdict(ff, ActSample, supp, lag, s.rung)}
			sink(&f.out)
		} else if s.agg.kind == aggDropped {
			absorb(s, a, v, fl, lag)
		} else {
			f.closeAgg(i, sink)
			openAgg(s, aggDropped, a, v, fl, lag)
		}
	}
}

// Tick advances stream time: closes expired aggregates and reports missing series.
func (f *Filter) Tick(now int64, sink Sink) {
	for i := range f.series {
		s := &f.series[i]
		if s.agg.kind != aggNone && now >= satMul(satAdd(s.agg.window, 1), f.p.WindowNs) {
			f.closeAgg(i, sink)
		}
		if s.hasLast && !s.missingReported {
			deadline := satAdd(s.lastArrivalNs, satMul(s.cfg.IntervalNs, int64(f.p.StaleFactor)))
			if now > deadline {
				nan := math.NaN()
				f.out = Output{s.id, KindMissing, deadline, deadline, deadline, nan, 0, nan, nan, nan, f.verdict(Missing, ActAnnotate, 0, 0, s.rung)}
				s.missingReported = true
				sink(&f.out)
			}
		}
	}
}

// Flush closes every open aggregate.
func (f *Filter) Flush(now int64, sink Sink) {
	for i := range f.series {
		f.closeAgg(i, sink)
	}
}
