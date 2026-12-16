package core

import "math"

// Kind is a series' monotonicity (SPEC.md 4.2).
type Kind uint8

const (
	KindGauge Kind = iota
	KindCounter
)

// String returns the wire name of the kind.
func (k Kind) String() string {
	if k == KindCounter {
		return "counter"
	}
	return "gauge"
}

// ParseKind is the inverse of Kind.String.
func ParseKind(s string) (Kind, bool) {
	switch s {
	case "gauge":
		return KindGauge, true
	case "counter":
		return KindCounter, true
	}
	return 0, false
}

// SeriesConfig holds per-series thresholds (SPEC.md 4.2). Times are nanoseconds.
type SeriesConfig struct {
	Kind               Kind
	ExpectedIntervalNs int64
	Min, Max           float64 // inclusive bounds; outside is CORRUPTED
	MaxStep            float64 // gauges only; +Inf disables
	MaxLagNs           int64
	MaxSkewNs          int64
	Budget             uint32 // 0 = derived
}

// DefaultSeriesConfig is the config of an unregistered series (SPEC.md 4.2).
func DefaultSeriesConfig() SeriesConfig {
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

// ColdMode selects how cold-path validity is treated (SPEC.md 4.1, ADR 7).
type ColdMode uint8

const (
	// ColdDisabled is the agent tier: cold hazards are not judged or flagged.
	ColdDisabled ColdMode = iota
	// ColdRequired is the gateway tier: expired cold results mark records UNCHECKED.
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

// DefaultTable is the table of SPEC.md 4.1.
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
		DefaultSeries:    DefaultSeriesConfig(),
	}
}

// Budget is the effective per-window budget of a series (SPEC.md 4.2): the configured
// value if > 0, else clamp(2 * (window / expected_interval), 4, u32::MAX).
func (t *ThresholdTable) Budget(c SeriesConfig) uint32 {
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
