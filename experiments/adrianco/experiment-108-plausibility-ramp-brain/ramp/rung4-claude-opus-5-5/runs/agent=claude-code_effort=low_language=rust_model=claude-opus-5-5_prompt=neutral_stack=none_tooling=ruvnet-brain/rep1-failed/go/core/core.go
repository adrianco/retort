// Package core is the native Go port of the Plausibility hot path (ADR 3).
//
// It implements SPEC.md exactly as the Rust reference crate
// plausibility-core does, and is checked against the same golden corpus
// (ADR 4). Integer arithmetic only, except value comparisons, the max_step
// subtraction and the summary sum (ADR 5). No allocation per sample: the
// series table is allocated in New.
package core

import "math"

// Flag bits (SPEC.md §3).
const (
	Missing      uint16 = 1 << 0
	Zeroed       uint16 = 1 << 1
	Overflowed   uint16 = 1 << 2
	Corrupted    uint16 = 1 << 3
	OutOfOrder   uint16 = 1 << 4
	TooRapid     uint16 = 1 << 5
	Infrequent   uint16 = 1 << 6
	Delayed      uint16 = 1 << 7
	Coordination uint16 = 1 << 8
	Degradation  uint16 = 1 << 9
	Unchecked    uint16 = 1 << 10
	Summarised   uint16 = 1 << 11

	HazardMask   uint16 = 0x03FF
	ColdMask     uint16 = Zeroed | Corrupted | Coordination | Degradation
	ReservedMask uint16 = 0xF000

	FormatVersion uint8 = 1
)

// Penalty per flag bit (SPEC.md §4).
var Penalty = [12]uint8{255, 128, 192, 192, 96, 32, 64, 64, 64, 48, 16, 0}

// Confidence is 255 minus the saturating sum of penalties of set bits.
func Confidence(flags uint16) uint8 {
	c := uint8(255)
	for i := 0; i < 12; i++ {
		if flags&(1<<uint(i)) != 0 {
			if Penalty[i] >= c {
				c = 0
			} else {
				c -= Penalty[i]
			}
		}
	}
	return c
}

type Action uint8

const (
	ActionPass Action = iota
	ActionAnnotate
	ActionDedup
	ActionSummarise
	ActionSample
)

var ActionNames = [5]string{"pass", "annotate", "dedup", "summarise", "sample"}

func (a Action) String() string { return ActionNames[a] }

const (
	RungPass uint8 = iota
	RungDedup
	RungSummarise
	RungSample
)

var RungNames = [4]string{"pass", "dedup", "summarise", "sample"}

// RungTarget is the ladder target for a window count (ADR 6).
func RungTarget(count, budget uint32) uint8 {
	b, c := uint64(budget), uint64(count)
	switch {
	case c <= b:
		return RungPass
	case c <= b*4:
		return RungDedup
	case c <= b*16:
		return RungSummarise
	default:
		return RungSample
	}
}

// Verdict is the 16-byte verdict (ADR 2).
type Verdict struct {
	Confidence       uint8
	Action           Action
	Flags            uint16
	Suppressed       uint32
	LagMs            uint32
	FormatVersion    uint8
	Rung             uint8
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
	b[13] = v.Rung
	b[14], b[15] = byte(v.ThresholdVersion), byte(v.ThresholdVersion>>8)
	return b
}

// VerdictFromBytes decodes a verdict; ok is false for invalid records.
func VerdictFromBytes(b [16]byte) (Verdict, bool) {
	flags := uint16(b[2]) | uint16(b[3])<<8
	if flags&ReservedMask != 0 || b[12] != FormatVersion || b[13] > RungSample || b[1] > uint8(ActionSample) {
		return Verdict{}, false
	}
	var sup, lag uint32
	for i := 0; i < 4; i++ {
		sup |= uint32(b[4+i]) << (8 * i)
		lag |= uint32(b[8+i]) << (8 * i)
	}
	return Verdict{b[0], Action(b[1]), flags, sup, lag, b[12], b[13], uint16(b[14]) | uint16(b[15])<<8}, true
}

type ValueKind uint8

const (
	Gauge ValueKind = iota
	Counter
)

type Sample struct {
	Series    uint64
	Seq       uint64
	EventNs   int64
	ArrivalNs int64
	Value     float64
	Kind      ValueKind
}

type RecordKind uint8

const (
	KindSample RecordKind = iota
	KindRun
	KindSummary
	KindMissing
)

var RecordKindNames = [4]string{"sample", "run", "summary", "missing"}

type Record struct {
	Kind            RecordKind
	Series          uint64
	FirstNs, LastNs int64
	Value           float64
	Count           uint32
	Sum, Min, Max   float64
	Verdict         Verdict
}

type Config struct {
	MaxSeries     int
	WindowNs      int64
	Budget        uint32
	GlobalBudget  uint32
	SampleKeep    uint32
	ValueLimit    float64
	OverflowLimit float64
	MaxStep       float64
	EwmaShift     uint32
	Warmup        uint32
	InfrequentNum int64
	InfrequentDen int64
	StaleFactor   int64
	DelayFactor   int64
	DelaySlackNs  int64
	MaxLagNs      int64
	ColdEnabled   bool
	ThresholdVer  uint16
}

func DefaultConfig() Config {
	return Config{
		MaxSeries: 4096, WindowNs: 1_000_000_000, Budget: 8, GlobalBudget: 100_000,
		SampleKeep: 8, ValueLimit: 1e12, OverflowLimit: 9223372036854775808.0, MaxStep: 1e9,
		EwmaShift: 3, Warmup: 4, InfrequentNum: 3, InfrequentDen: 2, StaleFactor: 3,
		DelayFactor: 4, DelaySlackNs: 50_000_000, MaxLagNs: 5_000_000_000,
		ColdEnabled: false, ThresholdVer: 1,
	}
}

// ---------------------------------------------------------- arithmetic ----

func satAdd(a, b int64) int64 {
	c := a + b
	if (b > 0 && c < a) || (b < 0 && c > a) {
		if b > 0 {
			return math.MaxInt64
		}
		return math.MinInt64
	}
	return c
}

func satSub(a, b int64) int64 {
	if b == math.MinInt64 {
		if a >= 0 {
			return math.MaxInt64
		}
		return a - b
	}
	return satAdd(a, -b)
}

func satMul(a, b int64) int64 {
	if a == 0 || b == 0 {
		return 0
	}
	c := a * b
	if c/b != a || (a == -1 && b == math.MinInt64) || (b == -1 && a == math.MinInt64) {
		if (a < 0) != (b < 0) {
			return math.MinInt64
		}
		return math.MaxInt64
	}
	return c
}

func satIncU32(x uint32) uint32 {
	if x == math.MaxUint32 {
		return x
	}
	return x + 1
}

func divEuclid(a, b int64) int64 {
	q := a / b
	if a%b < 0 {
		if b > 0 {
			q--
		} else {
			q++
		}
	}
	return q
}

func ewma(old, x int64, shift uint32) int64 {
	return satAdd(old, satSub(x, old)>>shift)
}

func intervalEwma(old, interval int64, shift uint32) int64 {
	x := interval
	if interval > satMul(old, 2) {
		x = satMul(old, 2)
	}
	if x < old {
		return ewma(old, x, shift+3)
	}
	return ewma(old, x, shift)
}

// SameValue is the dedup identity: equal bits, all NaNs equal.
func SameValue(a, b float64) bool {
	return (math.IsNaN(a) && math.IsNaN(b)) || math.Float64bits(a) == math.Float64bits(b)
}

func lagMs(lag int64) uint32 {
	if lag <= 0 {
		return 0
	}
	ms := lag / 1_000_000
	if ms > math.MaxUint32 {
		return math.MaxUint32
	}
	return uint32(ms)
}

func hash(id uint64) uint64 {
	z := id + 0x9E3779B97F4A7C15
	z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9
	z = (z ^ (z >> 27)) * 0x94D049BB133111EB
	return z ^ (z >> 31)
}

// --------------------------------------------------------------- state ----

type agg struct {
	active               bool
	kind                 RecordKind
	rung                 uint8
	count                uint32
	firstNs, lastNs      int64
	value, sum, min, max float64
	flags                uint16
	lagMs                uint32
}

type series struct {
	id                         uint64
	n                          uint32
	lastEventNs, lastArrivalNs int64
	lastSeq                    uint64
	lastValue                  float64
	hasValue                   bool
	ivlEwma                    int64
	ivlN                       uint32
	lagEwma                    int64
	lagN                       uint32
	deadlineNs                 int64
	missingReported            bool
	window                     int64
	windowCount                uint32
	rung                       uint8
	coldFlags                  uint16
	coldValidUntilNs           int64
	pending                    agg
}

const noDeadline = math.MaxInt64
const emptySlot = math.MaxUint32

// Stats are counters about the filter itself.
type Stats struct {
	SamplesIn, RecordsOut, UncheckedOverCap, Suppressed uint64
}

// Filter is the hot-path state machine. Not safe for concurrent use; the
// processor serialises access.
type Filter struct {
	cfg           Config
	series        []series
	index         []uint32
	mask          uint64
	globalWindow  int64
	globalCount   uint32
	globalStarted bool
	stats         Stats
	scratch       Record // reused output record: no allocation per sample
}

// Emit receives output records. The record is only valid during the call.
type Emit func(*Record)

func New(cfg Config) *Filter {
	capN := cfg.MaxSeries
	if capN < 1 {
		capN = 1
	}
	slots := 1
	for slots < capN*2 {
		slots <<= 1
	}
	idx := make([]uint32, slots)
	for i := range idx {
		idx[i] = emptySlot
	}
	return &Filter{cfg: cfg, series: make([]series, 0, capN), index: idx, mask: uint64(slots - 1)}
}

func (f *Filter) Config() Config   { return f.cfg }
func (f *Filter) Stats() Stats     { return f.stats }
func (f *Filter) SeriesCount() int { return len(f.series) }
func (f *Filter) windowNs() int64 {
	if f.cfg.WindowNs < 1 {
		return 1
	}
	return f.cfg.WindowNs
}

func (f *Filter) lookupOrInsert(id uint64) int {
	i := hash(id) & f.mask
	for {
		s := f.index[i]
		if s == emptySlot {
			break
		}
		if f.series[s].id == id {
			return int(s)
		}
		i = (i + 1) & f.mask
	}
	if len(f.series) >= cap(f.series) {
		return -1
	}
	n := len(f.series)
	f.series = append(f.series, series{id: id, deadlineNs: noDeadline, coldValidUntilNs: math.MinInt64})
	f.index[i] = uint32(n)
	return n
}

// ApplyCold installs cold-path flags for a series (ADR 8).
func (f *Filter) ApplyCold(id uint64, flags uint16, validUntilNs int64) bool {
	i := f.lookupOrInsert(id)
	if i < 0 {
		return false
	}
	f.series[i].coldFlags = flags & ColdMask
	f.series[i].coldValidUntilNs = validUntilNs
	return true
}

func (f *Filter) coldBits(s *series, now int64) uint16 {
	if f.cfg.ColdEnabled && now < s.coldValidUntilNs {
		return s.coldFlags & ColdMask
	}
	return Unchecked
}

func (f *Filter) emit(r *Record, out Emit) {
	f.stats.RecordsOut++
	f.stats.Suppressed += uint64(r.Verdict.Suppressed)
	out(r)
}

func (f *Filter) emitPending(s *series, out Emit) {
	a := s.pending
	if !a.active {
		return
	}
	s.pending = agg{}
	flags := a.flags | Summarised
	action := ActionSample
	switch a.kind {
	case KindRun:
		action = ActionDedup
	case KindSummary:
		action = ActionSummarise
	}
	f.scratch = Record{Kind: a.kind, Series: s.id, FirstNs: a.firstNs, LastNs: a.lastNs, Value: a.value,
		Count: a.count, Sum: a.sum, Min: a.min, Max: a.max,
		Verdict: Verdict{Confidence(flags), action, flags, a.count - 1, a.lagMs, FormatVersion, a.rung, f.cfg.ThresholdVer}}
	f.emit(&f.scratch, out)
}

func passAction(flags uint16) Action {
	if flags&HazardMask != 0 {
		return ActionAnnotate
	}
	return ActionPass
}

// Observe judges one sample and emits zero or more records.
func (f *Filter) Observe(smp *Sample, out Emit) {
	cfg := &f.cfg
	f.stats.SamplesIn++
	w := divEuclid(smp.ArrivalNs, f.windowNs())
	if !f.globalStarted || w > f.globalWindow {
		f.globalStarted = true
		f.globalWindow = w
		f.globalCount = 0
	}
	f.globalCount = satIncU32(f.globalCount)
	globalOver := f.globalCount > cfg.GlobalBudget
	lag := satSub(smp.ArrivalNs, smp.EventNs)

	idx := f.lookupOrInsert(smp.Series)
	if idx < 0 {
		f.stats.UncheckedOverCap++
		flags := Unchecked
		if globalOver {
			flags |= TooRapid
		}
		f.scratch = Record{Kind: KindSample, Series: smp.Series, FirstNs: smp.ArrivalNs, LastNs: smp.ArrivalNs,
			Value: smp.Value, Count: 1, Sum: smp.Value, Min: smp.Value, Max: smp.Value,
			Verdict: Verdict{Confidence(flags), passAction(flags), flags, 0, lagMs(lag), FormatVersion, RungPass, cfg.ThresholdVer}}
		f.emit(&f.scratch, out)
		return
	}
	s := &f.series[idx]

	if s.n == 0 {
		s.window = w
		s.windowCount = 0
	} else if w > s.window {
		f.emitPending(s, out)
		elapsed := w - s.window
		dec := s.rung
		if elapsed <= int64(s.rung) {
			dec = uint8(elapsed)
		}
		s.rung -= dec
		s.window = w
		s.windowCount = 0
	}
	s.windowCount = satIncU32(s.windowCount)
	if t := RungTarget(s.windowCount, cfg.Budget); t > s.rung {
		f.emitPending(s, out)
		s.rung = t
	}

	var flags uint16
	if s.windowCount > cfg.Budget || globalOver {
		flags |= TooRapid
	}
	if lag > cfg.MaxLagNs || (s.lagN >= cfg.Warmup && lag > satAdd(satMul(s.lagEwma, cfg.DelayFactor), cfg.DelaySlackNs)) {
		flags |= Delayed
	}
	if s.n > 0 && ((smp.Seq != 0 && s.lastSeq != 0 && smp.Seq <= s.lastSeq) || smp.EventNs < s.lastEventNs) {
		flags |= OutOfOrder
	}
	var interval int64
	if s.n > 0 {
		interval = satSub(smp.EventNs, s.lastEventNs)
	}
	if s.ivlN >= cfg.Warmup && interval > 0 && satMul(interval, cfg.InfrequentDen) > satMul(s.ivlEwma, cfg.InfrequentNum) {
		flags |= Infrequent
	}
	v := smp.Value
	valueOK := true
	switch {
	case math.IsNaN(v):
		flags |= Corrupted
		valueOK = false
	case math.IsInf(v, 0) || v >= cfg.OverflowLimit || v <= -cfg.OverflowLimit:
		flags |= Overflowed
		valueOK = false
	case v > cfg.ValueLimit || v < -cfg.ValueLimit:
		flags |= Corrupted
		valueOK = false
	default:
		if smp.Kind == Counter {
			if v < 0 || (s.hasValue && v < s.lastValue) {
				flags |= Overflowed
			}
		} else if s.hasValue {
			d := v - s.lastValue
			if d > cfg.MaxStep || d < -cfg.MaxStep {
				flags |= Corrupted
			}
		}
	}
	flags |= f.coldBits(s, smp.ArrivalNs)

	if flags&(OutOfOrder|TooRapid) == 0 && s.rung == RungPass && interval > 0 {
		if s.ivlN == 0 {
			s.ivlEwma = interval
		} else {
			s.ivlEwma = intervalEwma(s.ivlEwma, interval, cfg.EwmaShift)
		}
		s.ivlN = satIncU32(s.ivlN)
	}
	if flags&Delayed == 0 && lag >= 0 {
		if s.lagN == 0 {
			s.lagEwma = lag
		} else {
			s.lagEwma = ewma(s.lagEwma, lag, cfg.EwmaShift)
		}
		s.lagN = satIncU32(s.lagN)
	}
	if valueOK {
		s.lastValue = v
		s.hasValue = true
	}
	if smp.Seq > s.lastSeq {
		s.lastSeq = smp.Seq
	}
	if s.n == 0 || smp.EventNs > s.lastEventNs {
		s.lastEventNs = smp.EventNs
	}
	s.lastArrivalNs = smp.ArrivalNs
	s.n = satIncU32(s.n)
	s.missingReported = false
	if s.ivlN >= 1 {
		s.deadlineNs = satAdd(smp.ArrivalNs, satMul(s.ivlEwma, cfg.StaleFactor))
	} else {
		s.deadlineNs = noDeadline
	}

	lm := lagMs(lag)
	rung := s.rung
	if rung == RungPass {
		f.scratch = Record{Kind: KindSample, Series: s.id, FirstNs: smp.ArrivalNs, LastNs: smp.ArrivalNs, Value: v,
			Count: 1, Sum: v, Min: v, Max: v,
			Verdict: Verdict{Confidence(flags), passAction(flags), flags, 0, lm, FormatVersion, rung, cfg.ThresholdVer}}
		f.emit(&f.scratch, out)
		return
	}
	kind := KindSample
	switch rung {
	case RungDedup:
		kind = KindRun
	case RungSummarise:
		kind = KindSummary
	}
	p := &s.pending
	absorb := p.active && p.kind == kind && p.rung == rung &&
		(kind != KindRun || SameValue(p.value, v))
	if !absorb {
		f.emitPending(s, out)
		s.pending = agg{active: true, kind: kind, rung: rung, count: 1, firstNs: smp.ArrivalNs, lastNs: smp.ArrivalNs,
			value: v, sum: v, min: v, max: v, flags: flags, lagMs: lm}
	} else {
		p.count = satIncU32(p.count)
		p.lastNs = smp.ArrivalNs
		p.value = v
		p.sum = p.sum + v
		if v < p.min {
			p.min = v
		}
		if v > p.max {
			p.max = v
		}
		p.flags |= flags
		p.lagMs = lm
	}
	keep := cfg.SampleKeep
	if keep < 1 {
		keep = 1
	}
	if kind == KindSample && s.pending.count >= keep {
		f.emitPending(s, out)
	}
}

// Tick advances stream time: closes aggregates whose window has ended and
// reports series whose staleness deadline has passed.
func (f *Filter) Tick(nowNs int64, out Emit) {
	w := divEuclid(nowNs, f.windowNs())
	for i := range f.series {
		s := &f.series[i]
		if s.pending.active && w > s.window {
			f.emitPending(s, out)
		}
		if !s.missingReported && s.deadlineNs != noDeadline && nowNs > s.deadlineNs {
			f.emitPending(s, out)
			s.missingReported = true
			flags := Missing | f.coldBits(s, nowNs)
			nan := math.NaN()
			f.scratch = Record{Kind: KindMissing, Series: s.id, FirstNs: s.deadlineNs, LastNs: s.deadlineNs, Value: nan,
				Count: 1, Sum: 0, Min: nan, Max: nan,
				Verdict: Verdict{Confidence(flags), ActionAnnotate, flags, 0, 0, FormatVersion, s.rung, f.cfg.ThresholdVer}}
			f.emit(&f.scratch, out)
		}
	}
}

// Flush emits every open aggregate in series insertion order.
func (f *Filter) Flush(out Emit) {
	for i := range f.series {
		f.emitPending(&f.series[i], out)
	}
}
