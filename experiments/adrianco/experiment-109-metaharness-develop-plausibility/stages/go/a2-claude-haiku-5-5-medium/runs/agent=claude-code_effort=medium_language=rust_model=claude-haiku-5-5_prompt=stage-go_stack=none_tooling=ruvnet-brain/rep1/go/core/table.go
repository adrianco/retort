package plausibility

import "math"

// Kind is a series kind (SPEC.md 4.2).
type Kind uint8

const (
	KindGauge Kind = iota
	KindCounter
)

// SeriesConfig holds the per-series thresholds (SPEC.md 4.2).
type SeriesConfig struct {
	Kind               Kind
	ExpectedIntervalNs int64   // nominal event-time interval; must be > 0
	Min, Max           float64 // inclusive physical bounds
	MaxStep            float64 // gauges only; +Inf disables
	MaxLagNs           int64   // event-to-arrival lag above which DELAYED is set
	MaxSkewNs          int64   // arrival may precede event by at most this
	Budget             uint32  // 0 = derived (SPEC.md 4.2)
}

// DefaultSeriesConfig is the config of an unregistered series.
func DefaultSeriesConfig() SeriesConfig {
	return SeriesConfig{
		Kind:               KindGauge,
		ExpectedIntervalNs: 10_000_000_000,
		Min:                math.Inf(-1),
		Max:                math.Inf(1),
		MaxStep:            math.Inf(1),
		MaxLagNs:           2_000_000_000,
		MaxSkewNs:          1_000_000_000,
	}
}

// ColdMode selects how cold-path expiry is treated (SPEC.md 4.4).
type ColdMode uint8

const (
	// ColdDisabled is the agent tier: cold hazards are not judged or flagged.
	ColdDisabled ColdMode = iota
	// ColdRequired is the gateway tier: expired cold results mark records UNCHECKED.
	ColdRequired
)

// Table holds the global threshold parameters (SPEC.md 4.1).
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
	DefaultSeries    SeriesConfig
}

// DefaultTable returns the SPEC.md 4.1 defaults.
func DefaultTable() Table {
	return Table{
		Version:          1,
		WindowNs:         1_000_000_000,
		GlobalBudget:     100_000,
		SampleKeep:       10,
		MissingFactor:    3,
		InfrequentFactor: 2,
		ColdMode:         ColdDisabled,
		ColdValidUntilNs: math.MinInt64,
		Penalties:        DefaultPenalties,
		DefaultSeries:    DefaultSeriesConfig(),
	}
}

// Budget is the effective per-window budget of a series (SPEC.md 4.2): the configured
// value if > 0, else clamp(2 * (window / expected interval), 4, u32::MAX).
func (t *Table) Budget(c *SeriesConfig) uint32 {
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
