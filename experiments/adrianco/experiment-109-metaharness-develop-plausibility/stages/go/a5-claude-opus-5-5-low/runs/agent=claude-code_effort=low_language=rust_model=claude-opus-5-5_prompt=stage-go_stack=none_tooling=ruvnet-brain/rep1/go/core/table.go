package core

import "math"

// Kind of series.
type Kind uint8

const (
	Gauge Kind = iota
	Counter
)

func (k Kind) String() string {
	if k == Counter {
		return "counter"
	}
	return "gauge"
}

// ParseKind parses "gauge" or "counter".
func ParseKind(s string) (Kind, bool) {
	switch s {
	case "gauge":
		return Gauge, true
	case "counter":
		return Counter, true
	}
	return 0, false
}

// SeriesConfig holds per-series thresholds (SPEC.md 4.2).
type SeriesConfig struct {
	Kind               Kind
	ExpectedIntervalNs int64
	Min, Max           float64
	MaxStep            float64
	MaxLagNs           int64
	MaxSkewNs          int64
	Budget             uint32
}

// DefaultGauge is the config of an unregistered series.
func DefaultGauge() SeriesConfig {
	return SeriesConfig{Kind: Gauge, ExpectedIntervalNs: 10_000_000_000, Min: math.Inf(-1), Max: math.Inf(1),
		MaxStep: math.Inf(1), MaxLagNs: 2_000_000_000, MaxSkewNs: 1_000_000_000}
}

// ColdMode of the tier (ADRs 7, 8).
type ColdMode uint8

const (
	ColdDisabled ColdMode = iota
	ColdRequired
)

// ThresholdTable holds the global parameters (SPEC.md 4.1).
type ThresholdTable struct {
	Version          uint16
	WindowNs         int64
	GlobalBudget     uint32
	SampleKeep       uint32
	MissingFactor    int64
	InfrequentFactor int64
	ColdMode         ColdMode
	ColdValidUntilNs int64
	Penalties        [12]uint8
	DefaultSeries    SeriesConfig
}

// DefaultTable returns the version-1 defaults.
func DefaultTable() ThresholdTable {
	return ThresholdTable{Version: 1, WindowNs: 1_000_000_000, GlobalBudget: 100_000, SampleKeep: 10,
		MissingFactor: 3, InfrequentFactor: 2, ColdMode: ColdDisabled, ColdValidUntilNs: math.MinInt64,
		Penalties: DefaultPenalties, DefaultSeries: DefaultGauge()}
}

// Budget is the effective budget of a series (SPEC.md 4.2).
func (t *ThresholdTable) Budget(c *SeriesConfig) uint32 {
	if c.Budget > 0 {
		return c.Budget
	}
	iv := c.ExpectedIntervalNs
	if iv <= 0 {
		iv = 1
	}
	b := satMul(t.WindowNs/iv, 2)
	if b < 4 {
		b = 4
	}
	if b > math.MaxUint32 {
		b = math.MaxUint32
	}
	return uint32(b)
}

// ---- saturating i64 arithmetic (Rust semantics) ----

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
	if !(a == -1 && b == math.MinInt64) && !(b == -1 && a == math.MinInt64) {
		if c := a * b; c/b == a {
			return c
		}
	}
	if (a < 0) == (b < 0) {
		return math.MaxInt64
	}
	return math.MinInt64
}

func satNeg(a int64) int64 {
	if a == math.MinInt64 {
		return math.MaxInt64
	}
	return -a
}

// floorDiv is Rust div_euclid for a positive divisor.
func floorDiv(a, b int64) int64 {
	q := a / b
	if a%b < 0 {
		q--
	}
	return q
}

func remEuclid(a, b int64) int64 {
	r := a % b
	if r < 0 {
		r += b
	}
	return r
}
