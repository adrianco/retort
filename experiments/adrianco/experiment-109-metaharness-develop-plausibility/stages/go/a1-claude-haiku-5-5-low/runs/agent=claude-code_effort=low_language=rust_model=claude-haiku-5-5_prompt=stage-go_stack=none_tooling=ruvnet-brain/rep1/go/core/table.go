package core

import "math"

// Kind is a series kind (SPEC.md 4.2).
type Kind uint8

const (
	KindGauge Kind = iota
	KindCounter
)

// Name returns "gauge" or "counter".
func (k Kind) Name() string {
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
		Budget:             0,
	}
}

// ColdMode is the cold-path mode (SPEC.md 4.1).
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
	DefaultSeries    SeriesConfig
}

// DefaultTable is the SPEC.md 4.1 default table.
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

// Budget is the effective per-window budget of a series (SPEC.md 4.2).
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
