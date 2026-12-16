package core

import "math"

// Kind of a series.
type Kind uint8

const (
	KindGauge Kind = iota
	KindCounter
)

func (k Kind) String() string {
	if k == KindCounter {
		return "counter"
	}
	return "gauge"
}

// KindFromName parses "gauge" or "counter".
func KindFromName(s string) (Kind, bool) {
	switch s {
	case "gauge":
		return KindGauge, true
	case "counter":
		return KindCounter, true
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

// DefaultGauge is the configuration of an unregistered series.
func DefaultGauge() SeriesConfig {
	return SeriesConfig{
		Kind:               KindGauge,
		ExpectedIntervalNs: 10_000_000_000,
		Min:                math.Inf(-1),
		Max:                math.Inf(1),
		MaxStep:            math.Inf(1),
		MaxLagNs:           2_000_000_000,
		MaxSkewNs:          1_000_000_000,
		Budget:             0,
	}
}

// ColdMode says whether this tier requires cold-path results (ADRs 7, 8).
type ColdMode uint8

const (
	ColdDisabled ColdMode = iota
	ColdRequired
)

// ThresholdTable is the global threshold table (SPEC.md 4.1).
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

// DefaultTable returns the default threshold table.
func DefaultTable() ThresholdTable {
	return ThresholdTable{
		Version:          1,
		WindowNs:         1_000_000_000,
		GlobalBudget:     100_000,
		SampleKeep:       10,
		MissingFactor:    3,
		InfrequentFactor: 2,
		ColdMode:         ColdDisabled,
		ColdValidUntilNs: math.MinInt64,
		Penalties:        DefaultPenalties,
		DefaultSeries:    DefaultGauge(),
	}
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

// ---- i64 arithmetic matching Rust's saturating and euclidean operations --------------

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
	if (a == -1 && b == math.MinInt64) || (b == -1 && a == math.MinInt64) || c/b != a {
		if (a < 0) == (b < 0) {
			return math.MaxInt64
		}
		return math.MinInt64
	}
	return c
}

func satNeg(a int64) int64 {
	if a == math.MinInt64 {
		return math.MaxInt64
	}
	return -a
}

// floorDiv is Rust's div_euclid for a positive divisor.
func floorDiv(a, b int64) int64 {
	q := a / b
	if a%b < 0 {
		q--
	}
	return q
}

// remEuclid is Rust's rem_euclid for a positive divisor.
func remEuclid(a, b int64) int64 {
	r := a % b
	if r < 0 {
		r += b
	}
	return r
}
