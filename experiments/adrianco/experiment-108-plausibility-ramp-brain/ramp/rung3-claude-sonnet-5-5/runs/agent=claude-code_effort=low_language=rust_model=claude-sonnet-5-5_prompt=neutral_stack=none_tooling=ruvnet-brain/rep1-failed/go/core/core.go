// Package core is the native Go port of the Plausibility hot path. It mirrors
// crates/plausibility-core and SPEC.md exactly (ADR 3, 4, 5). Do not write
// expressions of the form x*y+z on floats: Go may fuse them on arm64.
package core

import (
	"math"
)

const FormatVersion = 1

const (
	FMissing     uint16 = 1 << 0
	FZeroed      uint16 = 1 << 1
	FOverflowed  uint16 = 1 << 2
	FCorrupted   uint16 = 1 << 3
	FOutOfOrder  uint16 = 1 << 4
	FTooRapid    uint16 = 1 << 5
	FInfrequent  uint16 = 1 << 6
	FDelayed     uint16 = 1 << 7
	FCoordinate  uint16 = 1 << 8
	FDegradation uint16 = 1 << 9
	FUnchecked   uint16 = 1 << 10
	FSummarised  uint16 = 1 << 11
	HazardMask   uint16 = 0x03ff
)

const (
	APass      uint8 = 0
	AAnnotate  uint8 = 1
	ADedup     uint8 = 2
	ASummarise uint8 = 3
	ASample    uint8 = 4
)

var Penalty = [11]uint8{255, 100, 200, 200, 100, 40, 60, 80, 100, 100, 128}

func Confidence(flags uint16) uint8 {
	c := 255
	for i := 0; i < 11; i++ {
		if flags&(1<<uint(i)) != 0 {
			c -= int(Penalty[i])
			if c < 0 {
				c = 0
			}
		}
	}
	return uint8(c)
}

type Kind uint8

const (
	KindSample Kind = iota
	KindRun
	KindSummary
	KindMissing
)

func (k Kind) Name() string {
	switch k {
	case KindSample:
		return "sample"
	case KindRun:
		return "run"
	case KindSummary:
		return "summary"
	}
	return "missing"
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

type Record struct {
	Series           uint64
	Kind             Kind
	T0, T1, A        int64
	V, Sum, Min, Max float64
	Verdict          Verdict
}

type Sample struct {
	Series uint64
	T, A   int64
	HasSeq bool
	Seq    int64
	V      float64
}

type SeriesConfig struct {
	ExpectedIntervalNs int64
	Min, Max           float64
	MaxStep            float64
	Monotonic          bool
	LagLimitNs         int64
}

func DefaultSeriesConfig() SeriesConfig {
	return SeriesConfig{Min: -1.0e18, Max: 1.0e18}
}

type Config struct {
	WindowNs         int64
	Budget           uint64
	GlobalBudget     uint64
	SampleKeep       uint64
	MaxSeries        int
	ThresholdVersion uint16
	StaleFactor      int64
	InfrequentFactor int64
	ColdRequired     bool
	DefaultSeries    SeriesConfig
}

func DefaultConfig() Config {
	return Config{WindowNs: 1_000_000_000, Budget: 100, GlobalBudget: 1_000_000, SampleKeep: 4,
		MaxSeries: 100_000, ThresholdVersion: 1, StaleFactor: 3, InfrequentFactor: 3,
		DefaultSeries: DefaultSeriesConfig()}
}

const (
	pNone = iota
	pRun
	pSummary
	pDropped
)

type pending struct {
	kind             uint8
	win              int64
	n                uint64
	t0, t1, a        int64
	v, sum, min, max float64
	flags            uint16
	lagMs            uint32
	rung             uint8
}

type series struct {
	id           uint64
	cfg          SeriesConfig
	hasLast      bool
	lastT        int64
	lastA        int64
	hasSeq       bool
	lastSeq      int64
	lastBits     uint64
	hasFinite    bool
	lastFinite   float64
	missingFired bool
	win          int64
	winCount     uint64
	rung         uint8
	keepCtr      uint64
	pend         pending
}

type Core struct {
	cfg               Config
	series            []series
	table             []uint32
	mask              int
	gwin              int64
	gcount            uint64
	coldUntil         int64
	UncheckedOverflow uint64
	scratch           Record // emitted by pointer; callers must copy (no allocation per record)
}

func hash(id uint64) uint64 {
	z := id + 0x9e3779b97f4a7c15
	z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9
	z = (z ^ (z >> 27)) * 0x94d049bb133111eb
	return z ^ (z >> 31)
}

func satMul64(a int64, b int64) int64 {
	if a == 0 || b == 0 {
		return 0
	}
	r := a * b
	if r/b != a || (a == math.MinInt64 && b == -1) || (b == math.MinInt64 && a == -1) {
		if (a < 0) != (b < 0) {
			return math.MinInt64
		}
		return math.MaxInt64
	}
	return r
}

func satSub64(a, b int64) int64 {
	r := a - b
	if b > 0 && r > a {
		return math.MinInt64
	}
	if b < 0 && r < a {
		return math.MaxInt64
	}
	return r
}

func satAdd64(a, b int64) int64 {
	r := a + b
	if b > 0 && r < a {
		return math.MaxInt64
	}
	if b < 0 && r > a {
		return math.MinInt64
	}
	return r
}

func satMulU(a, b uint64) uint64 {
	if a != 0 && b > math.MaxUint64/a {
		return math.MaxUint64
	}
	return a * b
}

func lagMsOf(lag int64) uint32 {
	if lag <= 0 {
		return 0
	}
	ms := lag / 1_000_000
	if ms > math.MaxUint32 {
		return math.MaxUint32
	}
	return uint32(ms)
}

func rungFor(count, budget uint64) uint8 {
	switch {
	case count <= budget:
		return 0
	case count <= satMulU(budget, 4):
		return 1
	case count <= satMulU(budget, 16):
		return 2
	}
	return 3
}

func (c *Core) mk(id uint64, kind Kind, action uint8, t0, t1, a int64, v float64, sum, mn, mx float64,
	flags uint16, suppressed uint64, lagMs uint32, rung uint8) Record {
	if suppressed > 0 {
		flags |= FSummarised
	}
	if suppressed > math.MaxUint32 {
		suppressed = math.MaxUint32
	}
	return Record{Series: id, Kind: kind, T0: t0, T1: t1, A: a, V: v, Sum: sum, Min: mn, Max: mx,
		Verdict: Verdict{Confidence: Confidence(flags), Action: action, Flags: flags, Suppressed: uint32(suppressed),
			LagMs: lagMs, FormatVersion: FormatVersion, Rung: rung, ThresholdVersion: c.cfg.ThresholdVersion}}
}

func (c *Core) flushPending(s *series, emit func(*Record)) {
	p := s.pend
	if p.kind == pNone {
		return
	}
	s.pend = pending{}
	switch p.kind {
	case pRun:
		c.scratch = c.mk(s.id, KindRun, ADedup, p.t0, p.t1, p.a, p.v, p.v, p.v, p.v, p.flags, p.n-1, p.lagMs, p.rung)
	case pSummary:
		c.scratch = c.mk(s.id, KindSummary, ASummarise, p.t0, p.t1, p.a, p.v, p.sum, p.min, p.max, p.flags, p.n-1, p.lagMs, p.rung)
	default:
		c.scratch = c.mk(s.id, KindSample, ASample, p.t0, p.t1, p.a, p.v, p.v, p.v, p.v, p.flags, p.n-1, p.lagMs, p.rung)
	}
	emit(&c.scratch)
}

func New(cfg Config) *Core {
	size := 2
	for size < cfg.MaxSeries*2 {
		size <<= 1
	}
	return &Core{cfg: cfg, series: make([]series, 0, cfg.MaxSeries), table: make([]uint32, size), mask: size - 1}
}

func (c *Core) Config() Config   { return c.cfg }
func (c *Core) SeriesCount() int { return len(c.series) }

func (c *Core) SetColdValidUntil(ns int64) { c.coldUntil = ns }

func (c *Core) find(id uint64) int {
	i := int(hash(id)) & c.mask
	for {
		e := c.table[i]
		if e == 0 {
			return -1
		}
		if c.series[e-1].id == id {
			return int(e - 1)
		}
		i = (i + 1) & c.mask
	}
}

func (c *Core) insert(id uint64, cfg SeriesConfig, win int64) int {
	if len(c.series) >= c.cfg.MaxSeries {
		return -1
	}
	idx := len(c.series)
	c.series = append(c.series, series{id: id, cfg: cfg, win: win})
	i := int(hash(id)) & c.mask
	for c.table[i] != 0 {
		i = (i + 1) & c.mask
	}
	c.table[i] = uint32(idx + 1)
	return idx
}

// Configure sets per-series thresholds, creating the series if needed.
func (c *Core) Configure(id uint64, cfg SeriesConfig) bool {
	if i := c.find(id); i >= 0 {
		c.series[i].cfg = cfg
		return true
	}
	return c.insert(id, cfg, 0) >= 0
}

func (c *Core) Observe(s *Sample, emit func(*Record)) {
	wn := c.cfg.WindowNs
	a := s.A
	var wRaw int64
	if a >= 0 {
		wRaw = a / wn
	}
	if wRaw > c.gwin {
		c.gwin = wRaw
		c.gcount = 0
	}
	wg := c.gwin
	c.gcount++
	globalRapid := c.gcount > c.cfg.GlobalBudget
	lagNs := satSub64(a, s.T)
	lagMs := lagMsOf(lagNs)

	idx := c.find(s.Series)
	if idx < 0 {
		idx = c.insert(s.Series, c.cfg.DefaultSeries, wg)
		if idx < 0 {
			c.UncheckedOverflow++
			c.scratch = c.mk(s.Series, KindSample, AAnnotate, s.T, s.T, a, s.V, s.V, s.V, s.V, FUnchecked, 0, lagMs, 0)
			emit(&c.scratch)
			return
		}
	}
	cfg := &c.cfg
	coldExpired := cfg.ColdRequired && a > c.coldUntil
	ser := &c.series[idx]

	w := ser.win
	if wRaw > w {
		w = wRaw
	}
	if w > ser.win {
		d := w - ser.win
		r := ser.rung
		for k := int64(0); k < d && r > 0; k++ {
			r--
		}
		ser.rung = r
		ser.win = w
		ser.winCount = 0
	}
	ser.winCount++
	if need := rungFor(ser.winCount, cfg.Budget); need > ser.rung {
		ser.rung = need
	}

	v := s.V
	finite := !math.IsNaN(v) && !math.IsInf(v, 0)
	var flags uint16
	if coldExpired {
		flags |= FUnchecked
	}
	if !finite {
		flags |= FCorrupted
	} else if v < ser.cfg.Min || v > ser.cfg.Max {
		flags |= FOverflowed
	}
	ooo := ser.hasLast && (s.T < ser.lastT || (s.HasSeq && ser.hasSeq && s.Seq <= ser.lastSeq))
	same := ser.hasLast && math.Float64bits(v) == ser.lastBits
	if ooo {
		flags |= FOutOfOrder
	} else {
		if finite && ser.hasFinite {
			if ser.cfg.Monotonic && v < ser.lastFinite {
				flags |= FOverflowed
			}
			d := v - ser.lastFinite
			if ser.cfg.MaxStep > 0.0 && math.Abs(d) > ser.cfg.MaxStep {
				flags |= FCorrupted
			}
		}
		if ser.hasLast && ser.cfg.ExpectedIntervalNs > 0 &&
			satSub64(s.T, ser.lastT) > satMul64(ser.cfg.ExpectedIntervalNs, cfg.InfrequentFactor) {
			flags |= FInfrequent
		}
	}
	if ser.cfg.LagLimitNs > 0 && lagNs > ser.cfg.LagLimitNs {
		flags |= FDelayed
	}
	if ser.rung > 0 || globalRapid {
		flags |= FTooRapid
	}

	first := !ser.hasLast
	if !ooo {
		ser.hasLast = true
		ser.lastT = s.T
		if s.HasSeq {
			ser.hasSeq = true
			ser.lastSeq = s.Seq
		}
		ser.lastBits = math.Float64bits(v)
		if finite {
			ser.hasFinite = true
			ser.lastFinite = v
		}
	}
	if first || a > ser.lastA {
		ser.lastA = a
	}
	ser.missingFired = false

	rung := ser.rung
	switch rung {
	case 0:
		c.flushPending(ser, emit)
		act := AAnnotate
		if flags == 0 {
			act = APass
		}
		c.scratch = c.mk(ser.id, KindSample, act, s.T, s.T, a, v, v, v, v, flags, 0, lagMs, rung)
		emit(&c.scratch)
	case 1:
		absorb := (flags&^FTooRapid) == 0 && same
		if absorb {
			if ser.pend.kind == pRun && ser.pend.win == w {
				p := &ser.pend
				p.n++
				p.t1 = s.T
				p.a = a
				p.flags |= flags
				p.lagMs = lagMs
				p.rung = rung
			} else {
				c.flushPending(ser, emit)
				ser.pend = pending{kind: pRun, win: w, n: 1, t0: s.T, t1: s.T, a: a, v: v, sum: v, min: v, max: v,
					flags: flags, lagMs: lagMs, rung: rung}
			}
		} else {
			c.flushPending(ser, emit)
			act := AAnnotate
			if flags == 0 {
				act = APass
			}
			c.scratch = c.mk(ser.id, KindSample, act, s.T, s.T, a, v, v, v, v, flags, 0, lagMs, rung)
			emit(&c.scratch)
		}
	case 2:
		if ser.pend.kind == pSummary && ser.pend.win == w {
			p := &ser.pend
			p.n++
			p.t1 = s.T
			p.a = a
			p.v = v
			p.sum = p.sum + v
			if v < p.min {
				p.min = v
			}
			if v > p.max {
				p.max = v
			}
			p.flags |= flags
			p.lagMs = lagMs
			p.rung = rung
		} else {
			c.flushPending(ser, emit)
			ser.pend = pending{kind: pSummary, win: w, n: 1, t0: s.T, t1: s.T, a: a, v: v, sum: 0.0 + v, min: v, max: v,
				flags: flags, lagMs: lagMs, rung: rung}
		}
	default:
		keepN := cfg.SampleKeep
		if keepN < 1 {
			keepN = 1
		}
		keep := ser.keepCtr%keepN == 0
		ser.keepCtr++
		if keep {
			f := flags
			var sup uint64
			t0 := s.T
			if ser.pend.kind == pDropped {
				sup = ser.pend.n
				f |= ser.pend.flags
				t0 = ser.pend.t0
				ser.pend = pending{}
			} else {
				c.flushPending(ser, emit)
			}
			c.scratch = c.mk(ser.id, KindSample, ASample, t0, s.T, a, v, v, v, v, f, sup, lagMs, rung)
			emit(&c.scratch)
		} else if ser.pend.kind == pDropped {
			p := &ser.pend
			p.n++
			p.t1 = s.T
			p.a = a
			p.v = v
			p.flags |= flags
			p.lagMs = lagMs
			p.rung = rung
		} else {
			c.flushPending(ser, emit)
			ser.pend = pending{kind: pDropped, win: w, n: 1, t0: s.T, t1: s.T, a: a, v: v, sum: v, min: v, max: v,
				flags: flags, lagMs: lagMs, rung: rung}
		}
	}
}

// Tick advances stream time (flushes finished windows, emits Missing records).
func (c *Core) Tick(now int64, emit func(*Record)) {
	var wnow int64
	if now >= 0 {
		wnow = now / c.cfg.WindowNs
	}
	for i := range c.series {
		ser := &c.series[i]
		if ser.pend.kind != pNone && ser.pend.win < wnow {
			c.flushPending(ser, emit)
		}
		e := ser.cfg.ExpectedIntervalNs
		if ser.hasLast && !ser.missingFired && e > 0 {
			stale := satMul64(e, c.cfg.StaleFactor)
			if satSub64(now, ser.lastA) > stale {
				ser.missingFired = true
				deadline := satAdd64(ser.lastA, stale)
				c.scratch = c.mk(ser.id, KindMissing, AAnnotate, deadline, deadline, now, 0, 0, 0, 0, FMissing, 0, 0, ser.rung)
				emit(&c.scratch)
			}
		}
	}
}

// Flush emits every pending record (end of stream).
func (c *Core) Flush(emit func(*Record)) {
	for i := range c.series {
		c.flushPending(&c.series[i], emit)
	}
}
