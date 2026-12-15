// Package core is the native Go port of the plausibility hot path. It mirrors
// plausibility-core (Rust) exactly: see SPEC.md. Only integer arithmetic,
// comparisons and the two permitted float operations (the max_step subtraction
// and the summary sum) are used; no expression here can be fused into an FMA.
package core

import "math"

// Flag bits (ADR 2).
const (
	Missing       uint16 = 1 << 0
	Zeroed        uint16 = 1 << 1
	Overflowed    uint16 = 1 << 2
	Corrupted     uint16 = 1 << 3
	OutOfOrder    uint16 = 1 << 4
	TooRapid      uint16 = 1 << 5
	TooInfrequent uint16 = 1 << 6
	Delayed       uint16 = 1 << 7
	Coordination  uint16 = 1 << 8
	Degradation   uint16 = 1 << 9
	Unchecked     uint16 = 1 << 10
	Summarised    uint16 = 1 << 11
	HazardMask    uint16 = 0x03FF
	ColdMask             = Zeroed | Corrupted | Coordination | Degradation
	ReservedMask  uint16 = 0xF000
)

const FormatVersion = 1

const (
	ActionPass      = 0
	ActionAnnotate  = 1
	ActionDedup     = 2
	ActionSummarise = 3
	ActionSample    = 4
)

var penalty = [12]uint32{200, 200, 160, 180, 60, 40, 60, 80, 100, 80, 64, 0}

// Confidence is 255 minus the penalties of the set flags, saturating at 0.
func Confidence(flags uint16) uint8 {
	var p uint32
	for i, pen := range penalty {
		if flags&(1<<uint(i)) != 0 {
			p += pen
		}
	}
	if p >= 255 {
		return 0
	}
	return uint8(255 - p)
}

// Verdict is the 16-byte record of ADR 2.
type Verdict struct {
	Confidence       uint8
	Action           uint8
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
	b[1] = v.Action
	b[2], b[3] = byte(v.Flags), byte(v.Flags>>8)
	for i := 0; i < 4; i++ {
		b[4+i] = byte(v.Suppressed >> (8 * uint(i)))
		b[8+i] = byte(v.LagMs >> (8 * uint(i)))
	}
	b[12] = v.FormatVersion
	b[13] = v.Rung
	b[14], b[15] = byte(v.ThresholdVersion), byte(v.ThresholdVersion>>8)
	return b
}

type Kind uint8

const (
	KindSample Kind = iota
	KindRun
	KindSummary
	KindMissing
)

func (k Kind) String() string {
	return [...]string{"sample", "run", "summary", "missing"}[k]
}

type Sample struct {
	Series  uint64
	T, A    int64
	HasSeq  bool
	Seq     uint64
	Value   float64
	Counter bool
}

type Record struct {
	Kind          Kind
	Series        uint64
	TFirst, T, A  int64
	Value         float64
	Count         uint64
	Sum, Min, Max float64
	Verdict       Verdict
}

type Config struct {
	MaxSeries        int
	WindowNs         int64
	Budget           uint32
	GlobalBudget     uint32
	SampleKeep       uint32
	MaxIntervalNs    int64
	StaleNs          int64
	MaxLagNs         int64
	MinValue         float64
	MaxValue         float64
	MaxStep          float64
	ThresholdVersion uint16
	ColdEnabled      bool
}

func DefaultConfig() Config {
	return Config{
		MaxSeries: 1024, WindowNs: 1_000_000_000, Budget: 10, GlobalBudget: 1000, SampleKeep: 10,
		MaxIntervalNs: 3_000_000_000, StaleNs: 3_000_000_000, MaxLagNs: 2_000_000_000,
		MinValue: 0, MaxValue: 1e9, MaxStep: 1e6, ThresholdVersion: 1,
	}
}

const (
	mNone = iota
	mRun
	mSum
	mDrop
)

type acc struct {
	mode                 uint8
	n                    uint64
	value, sum, min, max float64
	firstT, lastT, lastA int64
	flags                uint16
	maxLag               int64
}

type series struct {
	id              uint64
	hasLast         bool
	lastT, lastA    int64
	hasSeq          bool
	lastSeq         uint64
	hasV            bool
	lastV           float64
	hasWin          bool
	win             int64
	count           uint32
	rung            uint8
	keepCtr         uint32
	missingReported bool
	coldFlags       uint16
	coldUntil       int64
	acc             acc
}

type Counters struct {
	SamplesIn, RecordsOut, UncheckedSeries uint64
}

// Core is the hot-path state machine. Not safe for concurrent use.
type Core struct {
	cfg      Config
	series   []series
	index    []uint32
	mask     uint64
	gwin     int64
	gcount   uint32
	hasGwin  bool
	Counters Counters
}

func nextPow2(n int) int {
	p := 2
	for p < n {
		p <<= 1
	}
	return p
}

func New(cfg Config) *Core {
	ms := cfg.MaxSeries
	if ms < 1 {
		ms = 1
	}
	capa := nextPow2(ms * 2)
	return &Core{cfg: cfg, series: make([]series, 0, cfg.MaxSeries), index: make([]uint32, capa), mask: uint64(capa - 1)}
}

func (c *Core) Config() Config   { return c.cfg }
func (c *Core) SeriesCount() int { return len(c.series) }

func floorDiv(a, b int64) int64 {
	q := a / b
	if (a%b != 0) && ((a < 0) != (b < 0)) {
		q--
	}
	return q
}

func satSub(a, b int64) int64 {
	d := a - b
	if b > 0 && d > a {
		return math.MinInt64
	}
	if b < 0 && d < a {
		return math.MaxInt64
	}
	return d
}

func satAdd(a, b int64) int64 {
	s := a + b
	if b > 0 && s < a {
		return math.MaxInt64
	}
	if b < 0 && s > a {
		return math.MinInt64
	}
	return s
}

func rungFor(count, budget uint32) uint8 {
	c, b := uint64(count), uint64(budget)
	switch {
	case c <= b:
		return 0
	case c <= 4*b:
		return 1
	case c <= 16*b:
		return 2
	}
	return 3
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

func satU32(n uint64) uint32 {
	if n > math.MaxUint32 {
		return math.MaxUint32
	}
	return uint32(n)
}

func isFinite(v float64) bool { return !(math.IsNaN(v) || math.IsInf(v, 0)) }

func (c *Core) find(id uint64, insert bool) int {
	slot := ((id * 0x9E3779B97F4A7C15) >> 32) & c.mask
	for {
		e := c.index[slot]
		if e == 0 {
			if !insert || len(c.series) >= c.cfg.MaxSeries {
				return -1
			}
			c.series = append(c.series, series{id: id})
			i := len(c.series) - 1
			c.index[slot] = uint32(i + 1)
			return i
		}
		i := int(e - 1)
		if c.series[i].id == id {
			return i
		}
		slot = (slot + 1) & c.mask
	}
}

// SetCold publishes cold-path flags valid until validUntilNs (stream time).
func (c *Core) SetCold(id uint64, coldFlags uint16, validUntilNs int64) bool {
	i := c.find(id, true)
	if i < 0 {
		return false
	}
	c.series[i].coldFlags = coldFlags & ColdMask
	c.series[i].coldUntil = validUntilNs
	return true
}

func (c *Core) SetThresholdVersion(v uint16) { c.cfg.ThresholdVersion = v }

func (c *Core) verdict(fl uint16, action uint8, suppressed uint32, lag int64, rung uint8) Verdict {
	return Verdict{Confidence(fl), action, fl, suppressed, lagMs(lag), FormatVersion, rung, c.cfg.ThresholdVersion}
}

func (c *Core) emitAcc(i int, out func(*Record)) {
	a := c.series[i].acc
	rung := c.series[i].rung
	c.series[i].acc = acc{}
	if a.n == 0 {
		return
	}
	kind, action := KindSummary, uint8(ActionSample)
	switch a.mode {
	case mRun:
		kind, action = KindRun, ActionDedup
	case mSum:
		action = ActionSummarise
	}
	rec := Record{Kind: kind, Series: c.series[i].id, TFirst: a.firstT, T: a.lastT, A: a.lastA, Value: a.value,
		Count: a.n, Sum: a.sum, Min: a.min, Max: a.max,
		Verdict: c.verdict(a.flags|Summarised, action, satU32(a.n-1), a.maxLag, rung)}
	c.Counters.RecordsOut++
	out(&rec)
}

func (a *acc) absorb(s *Sample, fl uint16, lag int64) {
	v := s.Value
	if a.n == 0 {
		a.firstT = s.T
		a.sum, a.min, a.max = v, v, v
	} else {
		a.sum = a.sum + v
		if v < a.min {
			a.min = v
		}
		if v > a.max {
			a.max = v
		}
	}
	if a.mode != mRun {
		a.value = v
	}
	a.n++
	a.lastT, a.lastA = s.T, s.A
	a.flags |= fl
	if lag > a.maxLag {
		a.maxLag = lag
	}
}

func (c *Core) emitSample(i int, s *Sample, fl uint16, dropped uint64, lag int64, out func(*Record)) {
	rung := c.series[i].rung
	if dropped > 0 {
		fl |= Summarised
	}
	var action uint8
	if rung == 0 {
		if fl&HazardMask != 0 {
			action = ActionAnnotate
		} else {
			action = ActionPass
		}
	} else {
		action = [...]uint8{ActionPass, ActionDedup, ActionSummarise, ActionSample}[rung]
	}
	rec := Record{Kind: KindSample, Series: s.Series, TFirst: s.T, T: s.T, A: s.A, Value: s.Value, Count: 1,
		Sum: s.Value, Min: s.Value, Max: s.Value, Verdict: c.verdict(fl, action, satU32(dropped), lag, rung)}
	c.Counters.RecordsOut++
	out(&rec)
}

// Observe judges one sample; zero or more records are passed to out.
func (c *Core) Observe(s *Sample, out func(*Record)) {
	c.Counters.SamplesIn++
	budget := c.cfg.Budget
	w := floorDiv(s.A, c.cfg.WindowNs)
	if !c.hasGwin || c.gwin != w {
		c.hasGwin, c.gwin, c.gcount = true, w, 0
	}
	if c.gcount != math.MaxUint32 {
		c.gcount++
	}
	globalRapid := c.gcount > c.cfg.GlobalBudget
	lag := satSub(s.A, s.T)

	i := c.find(s.Series, true)
	if i < 0 {
		c.Counters.UncheckedSeries++
		fl := Unchecked
		if globalRapid {
			fl |= TooRapid
		}
		rec := Record{Kind: KindSample, Series: s.Series, TFirst: s.T, T: s.T, A: s.A, Value: s.Value, Count: 1,
			Sum: s.Value, Min: s.Value, Max: s.Value, Verdict: c.verdict(fl, ActionAnnotate, 0, lag, 0)}
		c.Counters.RecordsOut++
		out(&rec)
		return
	}

	st := &c.series[i]
	if st.hasWin && st.win != w {
		if st.acc.mode == mRun || st.acc.mode == mSum {
			c.emitAcc(i, out)
		}
		steps := satSub(w, st.win)
		if steps < 1 {
			steps = 1
		}
		if steps > 4 {
			steps = 4
		}
		if rungFor(st.count, budget) < st.rung {
			st.rung--
		}
		for k := int64(1); k < steps; k++ {
			if st.rung > 0 {
				st.rung--
			}
		}
		st.count = 0
	}
	st.hasWin, st.win = true, w
	if st.count != math.MaxUint32 {
		st.count++
	}
	if t := rungFor(st.count, budget); t > st.rung {
		st.rung = t
	}

	var fl uint16
	cfg := &c.cfg
	ooo := false
	if st.hasLast {
		if s.T < st.lastT {
			ooo = true
		}
		if s.HasSeq && st.hasSeq {
			if s.Seq <= st.lastSeq {
				ooo = true
			} else if st.lastSeq != math.MaxUint64 && s.Seq > st.lastSeq+1 {
				fl |= Missing
			}
		}
	}
	if ooo {
		fl |= OutOfOrder
	} else {
		if st.hasLast && satSub(s.T, st.lastT) > cfg.MaxIntervalNs {
			fl |= TooInfrequent
		}
		st.lastT, st.hasLast = s.T, true
		if s.HasSeq {
			st.lastSeq, st.hasSeq = s.Seq, true
		}
	}
	st.lastA = s.A
	st.missingReported = false
	if lag > cfg.MaxLagNs {
		fl |= Delayed
	}
	v := s.Value
	if !isFinite(v) {
		fl |= Corrupted
	} else {
		if v < cfg.MinValue || v > cfg.MaxValue {
			fl |= Overflowed
		}
		if st.hasV {
			if s.Counter && v < st.lastV {
				fl |= Overflowed
			}
			d := float64(v - st.lastV) // explicit conversion forbids fusing
			ad := d
			if d < 0 {
				ad = -d
			}
			if ad > cfg.MaxStep {
				fl |= Corrupted
			}
		}
		st.lastV, st.hasV = v, true
	}
	if globalRapid || st.count > budget {
		fl |= TooRapid
	}
	if cfg.ColdEnabled {
		if s.A < st.coldUntil {
			fl |= st.coldFlags
		} else {
			fl |= Unchecked
		}
	}

	rung := st.rung
	var need uint8
	switch rung {
	case 0:
		need = mNone
	case 1:
		need = mRun
	case 2:
		need = mSum
	default:
		need = mDrop
	}
	if st.acc.mode != need && st.acc.mode != mNone {
		c.emitAcc(i, out)
	}
	switch rung {
	case 0:
		c.emitSample(i, s, fl, 0, lag, out)
	case 1:
		if st.acc.mode == mRun && math.Float64bits(st.acc.value) == math.Float64bits(s.Value) {
			st.acc.absorb(s, fl, lag)
		} else {
			if st.acc.mode == mRun {
				c.emitAcc(i, out)
			}
			c.emitSample(i, s, fl, 0, lag, out)
			st.acc = acc{mode: mRun, value: s.Value}
		}
	case 2:
		st.acc.mode = mSum
		st.acc.absorb(s, fl, lag)
	default:
		keep := cfg.SampleKeep
		if keep < 1 {
			keep = 1
		}
		st.keepCtr++
		if st.keepCtr%keep == 0 {
			a := st.acc
			st.acc = acc{}
			c.emitSample(i, s, fl|a.flags, a.n, lag, out)
		} else {
			st.acc.mode = mDrop
			st.acc.absorb(s, fl, lag)
		}
	}
}

// Tick advances stream time: flushes ended windows and reports missing updates.
func (c *Core) Tick(now int64, out func(*Record)) {
	w := floorDiv(now, c.cfg.WindowNs)
	for i := range c.series {
		st := &c.series[i]
		if (st.acc.mode == mRun || st.acc.mode == mSum) && st.hasWin && st.win != w {
			c.emitAcc(i, out)
		}
		if st.hasLast && !st.missingReported && satSub(now, st.lastA) > c.cfg.StaleNs {
			st.missingReported = true
			nan := math.NaN()
			rec := Record{Kind: KindMissing, Series: st.id, TFirst: st.lastT, T: st.lastT, A: satAdd(st.lastA, c.cfg.StaleNs),
				Value: nan, Count: 1, Sum: nan, Min: nan, Max: nan, Verdict: c.verdict(Missing, ActionAnnotate, 0, 0, st.rung)}
			c.Counters.RecordsOut++
			out(&rec)
		}
	}
}

// Flush emits everything pending (end of stream).
func (c *Core) Flush(out func(*Record)) {
	for i := range c.series {
		if c.series[i].acc.mode != mNone {
			c.emitAcc(i, out)
		}
	}
}
