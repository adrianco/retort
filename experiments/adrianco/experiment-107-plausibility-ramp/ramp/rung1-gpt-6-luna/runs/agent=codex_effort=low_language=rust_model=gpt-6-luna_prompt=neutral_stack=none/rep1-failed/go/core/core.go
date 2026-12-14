// Package core is the dependency-free native Go port of plausibility-core.
package core

import "math"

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
)

type Sample struct {
	SeriesID                   uint64
	EventTimeNS, ArrivalTimeNS int64
	Sequence                   uint64
	Value                      float64
}
type Verdict struct {
	Confidence, Action  uint8
	Flags               uint16
	Suppressed          uint32
	LagMS               uint32
	FormatVersion, Rung uint8
	ThresholdVersion    uint16
}
type Config struct {
	WindowNS                         int64
	Budget, GlobalBudget, SampleKeep uint32
	ExpectedIntervalNS, MaxLagNS     int64
	MinValue, MaxValue, MaxStep      float64
	ThresholdVersion                 uint16
}
type state struct {
	id                uint64
	used              bool
	event, arrival    int64
	sequence          uint64
	value             float64
	window            int64
	count             uint32
	rung              uint8
	sampleCounter     uint32
	pendingSuppressed uint32
}
type Core struct {
	cfg          Config
	states       []state
	gw           int64
	gc, overflow uint32
}

func DefaultConfig() Config {
	return Config{WindowNS: 1e9, Budget: 100, GlobalBudget: 100000, SampleKeep: 16, ExpectedIntervalNS: 10e9, MaxLagNS: 5e9, MinValue: math.Inf(-1), MaxValue: math.Inf(1), MaxStep: math.Inf(1), ThresholdVersion: 1}
}
func New(c Config, maxSeries int) *Core {
	return &Core{cfg: c, states: make([]state, maxSeries), gw: math.MinInt64}
}
func (c *Core) Observe(x Sample) Verdict {
	i := -1
	free := -1
	for n, s := range c.states {
		if s.used && s.id == x.SeriesID {
			i = n
			break
		}
		if !s.used && free < 0 {
			free = n
		}
	}
	isNew := i < 0
	if i < 0 {
		i = free
		if i < 0 {
			return c.make(Unchecked, 0, 0)
		}
		c.states[i] = state{id: x.SeriesID, used: true, event: x.EventTimeNS, arrival: x.ArrivalTimeNS, sequence: x.Sequence, value: x.Value, window: math.MinInt64}
	}
	s := &c.states[i]
	win := int64(0)
	if c.cfg.WindowNS > 0 {
		win = x.ArrivalTimeNS / c.cfg.WindowNS
	}
	if win != s.window {
		if s.window != math.MinInt64 {
			target := uint8(0)
			if s.count > c.cfg.Budget*16 {
				target = 3
			} else if s.count > c.cfg.Budget*4 {
				target = 2
			} else if s.count > c.cfg.Budget {
				target = 1
			}
			if target >= s.rung {
				s.rung = target
			} else {
				s.rung--
			}
		}
		s.window = win
		s.count = 0
	}
	s.count++
	flags := uint16(0)
	if c.gw != win {
		c.gw = win
		c.gc = 0
	}
	c.gc++
	if c.gc > c.cfg.GlobalBudget {
		flags |= TooRapid
	}
	interval := x.ArrivalTimeNS - s.arrival
	sameValue := math.Float64bits(x.Value) == math.Float64bits(s.value)
	lag := x.ArrivalTimeNS - x.EventTimeNS
	if x.Sequence < s.sequence || x.EventTimeNS < s.event {
		flags |= OutOfOrder
	}
	if !isNew && interval > c.cfg.ExpectedIntervalNS*3 {
		flags |= Infrequent
	}
	if !isNew && interval >= 0 && interval < c.cfg.ExpectedIntervalNS/16 {
		flags |= TooRapid
	}
	if lag > c.cfg.MaxLagNS {
		flags |= Delayed
	}
	if math.IsNaN(x.Value) || math.IsInf(x.Value, 0) || x.Value < c.cfg.MinValue || x.Value > c.cfg.MaxValue {
		flags |= Overflowed
	}
	if math.Abs(x.Value-s.value) > c.cfg.MaxStep {
		flags |= Corrupted
	}
	s.event = x.EventTimeNS
	s.arrival = x.ArrivalTimeNS
	s.sequence = x.Sequence
	s.value = x.Value
	v := c.make(flags, s.rung, lag)
	target := uint8(0)
	if s.count > c.cfg.Budget*16 {
		target = 3
	} else if s.count > c.cfg.Budget*4 {
		target = 2
	} else if s.count > c.cfg.Budget {
		target = 1
	}
	if target > s.rung {
		s.rung = target
		v.Rung = target
	}
	switch s.rung {
	case 1:
		v.Action = 2
		if sameValue && s.count > 1 {
			v.Suppressed = 1
			v.Flags |= Summarised
		}
	case 2:
		v.Action = 3
		v.Flags |= Summarised
		v.Suppressed = 1
	case 3:
		v.Action = 4
		v.Flags |= Summarised
		s.sampleCounter++
		keep := c.cfg.SampleKeep
		if keep < 1 {
			keep = 1
		}
		if s.sampleCounter < keep {
			s.pendingSuppressed++
			v.Suppressed = s.pendingSuppressed
		} else {
			v.Suppressed = s.pendingSuppressed + keep - 1
			s.pendingSuppressed = 0
			s.sampleCounter = 0
		}
	}
	return v
}
func (c *Core) make(flags uint16, rung uint8, lag int64) Verdict {
	n := 0
	for b := flags; b != 0; b &= b - 1 {
		n++
	}
	conf := 255 - n*20
	if conf < 0 {
		conf = 0
	}
	if lag < 0 {
		lag = 0
	}
	return Verdict{Confidence: uint8(conf), Flags: flags, LagMS: uint32(lag / 1e6), FormatVersion: 1, Rung: rung, ThresholdVersion: c.cfg.ThresholdVersion}
}
func (v Verdict) Bytes() [16]byte {
	var b [16]byte
	b[0] = v.Confidence
	b[1] = v.Action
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
func put32(b []byte, n uint32) {
	b[0] = byte(n)
	b[1] = byte(n >> 8)
	b[2] = byte(n >> 16)
	b[3] = byte(n >> 24)
}
