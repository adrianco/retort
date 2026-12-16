package core

import "math"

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

// SeriesConfig is SPEC.md 4.2.
type SeriesConfig struct {
	Kind               Kind
	ExpectedIntervalNs int64
	Min, Max           float64
	MaxStep            float64
	MaxLagNs           int64
	MaxSkewNs          int64
	Budget             uint32
}

// DefaultSeries is the config of an unregistered series.
func DefaultSeries() SeriesConfig {
	return SeriesConfig{Kind: Gauge, ExpectedIntervalNs: 10_000_000_000, Min: math.Inf(-1), Max: math.Inf(1),
		MaxStep: math.Inf(1), MaxLagNs: 2_000_000_000, MaxSkewNs: 1_000_000_000}
}

type ColdMode uint8

const (
	ColdDisabled ColdMode = iota
	ColdRequired
)

// Table is the threshold table (SPEC.md 4.1).
type Table struct {
	Version          uint16
	WindowNs         int64
	GlobalBudget     uint32
	SampleKeep       uint32
	MissingFactor    int64
	InfrequentFactor int64
	ColdMode         ColdMode
	ColdValidUntilNs int64
	Penalties        [12]uint8
	DefaultSeriesCfg SeriesConfig
}

// DefaultTable returns the SPEC.md 4.1 defaults.
func DefaultTable() Table {
	return Table{Version: 1, WindowNs: 1_000_000_000, GlobalBudget: 100_000, SampleKeep: 10,
		MissingFactor: 3, InfrequentFactor: 2, ColdMode: ColdDisabled, ColdValidUntilNs: math.MinInt64,
		Penalties: DefaultPenalties, DefaultSeriesCfg: DefaultSeries()}
}

// EffectiveBudget is the series budget, derived when not configured.
func (t *Table) EffectiveBudget(c *SeriesConfig) uint32 {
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

func satMul(a, b int64) int64 {
	if a == 0 || b == 0 {
		return 0
	}
	c := a * b
	if c/b != a || (a == math.MinInt64 && b == -1) || (b == math.MinInt64 && a == -1) {
		if (a < 0) != (b < 0) {
			return math.MinInt64
		}
		return math.MaxInt64
	}
	return c
}

func satAdd(a, b int64) int64 {
	c := a + b
	if a > 0 && b > 0 && c < 0 {
		return math.MaxInt64
	}
	if a < 0 && b < 0 && c >= 0 {
		return math.MinInt64
	}
	return c
}

func satSub(a, b int64) int64 {
	c := a - b
	if a >= 0 && b < 0 && c < 0 {
		return math.MaxInt64
	}
	if a < 0 && b > 0 && c >= 0 {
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

// floorDiv is division rounding towards -inf (Rust div_euclid for positive divisors).
func floorDiv(a, b int64) int64 {
	q := a / b
	if a%b != 0 && (a < 0) != (b < 0) {
		q--
	}
	return q
}
