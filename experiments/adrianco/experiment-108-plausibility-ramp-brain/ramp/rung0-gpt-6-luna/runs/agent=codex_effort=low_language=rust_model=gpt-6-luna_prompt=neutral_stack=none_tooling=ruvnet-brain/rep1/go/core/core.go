// Package core is the native Go port of plausibility-core. Keep verdict fields,
// flag assignments, thresholds and operation order in sync with SPEC.md.
package core

import "math"

const (
	Missing uint16 = 1 << iota
	Zeroed
	Overflowed
	Corrupted
	OutOfOrder
	TooRapid
	Infrequent
	Delayed
	Coordination
	Degradation
	Unchecked
	Summarised
)

type Action uint8

const (
	Pass Action = iota
	Annotate
	Dedup
	Summarise
	SampleAction
)

type Rung uint8

const (
	PassRung Rung = iota
	Deduplicate
	SummariseRung
	SampleRung
)

type Verdict struct {
	Confidence       uint8
	Action           Action
	Flags            uint16
	Suppressed       uint32
	LagMS            uint32
	FormatVersion    uint8
	Rung             uint8
	ThresholdVersion uint16
}

func (v Verdict) Bytes() [16]byte {
	var b [16]byte
	b[0] = v.Confidence
	b[1] = byte(v.Action)
	b[2] = byte(v.Flags)
	b[3] = byte(v.Flags >> 8)
	put32(b[4:8], v.Suppressed)
	put32(b[8:12], v.LagMS)
	b[12] = v.FormatVersion
	b[13] = v.Rung
	b[14] = byte(v.ThresholdVersion)
	b[15] = byte(v.ThresholdVersion >> 8)
	return b
}
func put32(b []byte, v uint32) {
	b[0] = byte(v)
	b[1] = byte(v >> 8)
	b[2] = byte(v >> 16)
	b[3] = byte(v >> 24)
}

type Config struct {
	WindowNS                         int64
	Budget, GlobalBudget, SampleKeep uint32
	MaxSeries                        int
	StaleAfterNS                     int64
	MaxLagMS                         uint32
	MaxStep                          float64
	ThresholdVersion                 uint16
}

func DefaultConfig() Config {
	return Config{WindowNS: 1_000_000_000, Budget: 100, GlobalBudget: 100_000, SampleKeep: 16, MaxSeries: 100_000, StaleAfterNS: 5_000_000_000, MaxLagMS: 1000, MaxStep: math.Inf(1), ThresholdVersion: 1}
}

type Input struct {
	SeriesID                   uint64
	EventTimeNS, ArrivalTimeNS int64
	Sequence                   uint64
	Value                      float64
	Counter                    bool
}
type state struct {
	id             uint64
	used, have     bool
	event, arrival int64
	seq            uint64
	value          float64
	window         int64
	count          uint32
	rung           Rung
	sampleCount    uint32
}
type Core struct {
	cfg                 Config
	series              []state
	globalWindow        int64
	globalCount         uint32
	CardinalityOverflow uint64
}

func New(cfg Config) *Core {
	if cfg.MaxSeries < 0 {
		cfg.MaxSeries = 0
	}
	return &Core{cfg: cfg, series: make([]state, cfg.MaxSeries), globalWindow: math.MinInt64}
}
func penalty(flags uint16) uint8 {
	c := uint8(255)
	for _, p := range []struct {
		f uint16
		n uint8
	}{{Missing, 80}, {Zeroed, 80}, {Overflowed, 100}, {Corrupted, 90}, {OutOfOrder, 70}, {TooRapid, 30}, {Infrequent, 25}, {Delayed, 40}, {Coordination, 60}, {Degradation, 80}, {Unchecked, 50}} {
		if flags&p.f != 0 {
			if p.n > c {
				c = 0
			} else {
				c -= p.n
			}
		}
	}
	return c
}
func (c *Core) find(id uint64) *state {
	for i := range c.series {
		if c.series[i].used && c.series[i].id == id {
			return &c.series[i]
		}
	}
	for i := range c.series {
		if !c.series[i].used {
			c.series[i].used = true
			c.series[i].id = id
			c.series[i].window = math.MinInt64
			return &c.series[i]
		}
	}
	c.CardinalityOverflow++
	return nil
}
func (c *Core) Observe(x Input) Verdict {
	cfg := c.cfg
	window := cfg.WindowNS
	if window <= 0 { window = 1 }
	win := x.ArrivalTimeNS / window
	if x.ArrivalTimeNS < 0 && x.ArrivalTimeNS%window != 0 {
		win--
	}
	if win != c.globalWindow {
		c.globalWindow = win
		c.globalCount = 0
	}
	c.globalCount++
	s := c.find(x.SeriesID)
	if s == nil {
		return Verdict{Flags: Unchecked, FormatVersion: 1, ThresholdVersion: cfg.ThresholdVersion}
	}
	flags := uint16(0)
	lag := uint32(0)
	if x.ArrivalTimeNS >= x.EventTimeNS {
		delta := x.ArrivalTimeNS - x.EventTimeNS
		if delta/1_000_000 > math.MaxUint32 { lag = math.MaxUint32 } else { lag = uint32(delta / 1_000_000) }
	} else {
		flags |= Corrupted
	}
	if lag > cfg.MaxLagMS {
		flags |= Delayed
	}
	if s.have {
		if x.EventTimeNS < s.event || x.Sequence < s.seq {
			flags |= OutOfOrder
		}
		if x.Counter && !math.IsNaN(x.Value) && !math.IsInf(x.Value, 0) && !math.IsNaN(s.value) && !math.IsInf(s.value, 0) && x.Value < s.value && s.value > 0 {
			flags |= Overflowed
		}
		if math.IsNaN(x.Value) || math.IsInf(x.Value, 0) {
			flags |= Corrupted
		}
		if !math.IsNaN(x.Value) && !math.IsNaN(s.value) && math.Abs(x.Value-s.value) > cfg.MaxStep {
			flags |= Corrupted
		}
		if x.ArrivalTimeNS > s.arrival && x.ArrivalTimeNS-s.arrival > cfg.StaleAfterNS {
			flags |= Missing
		}
		if x.ArrivalTimeNS-s.arrival > cfg.WindowNS*4 {
			flags |= Infrequent
		}
	}
	if c.globalCount > cfg.GlobalBudget {
		flags |= TooRapid
	}
	if s.window != win {
		switch s.rung {
		case SampleRung:
			s.rung = SummariseRung
		case SummariseRung:
			s.rung = Deduplicate
		case Deduplicate:
			s.rung = PassRung
		}
		s.window = win
		s.count = 0
	}
	s.count++
	target := PassRung
		if uint64(s.count) > uint64(cfg.Budget)*16 {
		target = SampleRung
	} else if uint64(s.count) > uint64(cfg.Budget)*4 {
		target = SummariseRung
	} else if s.count > cfg.Budget {
		target = Deduplicate
	}
	if target > s.rung {
		s.rung = target
	}
	rung := s.rung
	act := Pass
	var suppressed uint32
	switch rung {
	case Deduplicate:
		act = Dedup
		flags |= Summarised
		suppressed = 1
	case SummariseRung:
		act = Summarise
		flags |= Summarised
		suppressed = 3
	case SampleRung:
		act = SampleAction
		s.sampleCount++
		if s.sampleCount%max32(cfg.SampleKeep, 1) != 0 {
			flags |= Summarised
			suppressed = 1
		} else {
			flags |= Summarised
			suppressed = max32(cfg.SampleKeep, 1) - 1
		}
	}
	s.event = x.EventTimeNS
	s.arrival = x.ArrivalTimeNS
	s.seq = x.Sequence
	s.value = x.Value
	s.have = true
	return Verdict{Confidence: penalty(flags), Action: act, Flags: flags, Suppressed: suppressed, LagMS: lag, FormatVersion: 1, Rung: uint8(rung), ThresholdVersion: cfg.ThresholdVersion}
}
func max32(a, b uint32) uint32 {
	if a > b {
		return a
	}
	return b
}
func (c *Core) Tick(now int64) []MissingRecord {
	out := make([]MissingRecord, 0)
	for _, s := range c.series {
		if s.used && s.have && now > s.arrival+c.cfg.StaleAfterNS {
			deadline := s.arrival + c.cfg.StaleAfterNS
			out = append(out, MissingRecord{s.id, deadline, Verdict{Confidence: penalty(Missing), Action: Annotate, Flags: Missing, FormatVersion: 1, ThresholdVersion: c.cfg.ThresholdVersion}})
		}
	}
	return out
}

type MissingRecord struct {
	SeriesID   uint64
	DeadlineNS int64
	Verdict    Verdict
}
