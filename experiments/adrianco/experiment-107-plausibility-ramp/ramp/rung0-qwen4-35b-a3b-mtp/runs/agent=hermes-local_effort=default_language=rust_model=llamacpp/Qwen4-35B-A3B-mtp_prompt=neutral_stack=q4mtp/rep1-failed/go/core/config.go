// Threshold table and per-series configuration (SPEC.md §4, §7; ADR 8).
//
// Native Go port of plausibility-core/src/config.rs. Rust's Option<f> maps to
// a nil pointer; the effective-config resolution is identical.

package core

import "math"

// Defaults (SPEC.md §12.6).
const (
	DefaultWindowNs           uint64 = 1_000_000_000
	DefaultBudget             uint32 = 100
	DefaultGlobalBudget       uint32 = 10_000
	DefaultSampleKeep         uint32 = 16
	DefaultMissingFactor      uint32 = 3
	DefaultInfrequentFactor   uint32 = 3
	DefaultExpectedIntervalNs uint64 = 60_000_000_000
	DefaultMaxSeries          int    = 65_536
)

// NoTime is the sentinel for "no deadline" / "never valid" times (i64::MIN).
const NoTime int64 = math.MinInt64

// SeriesEntry holds per-series overrides published by the cold path
// (SPEC.md §7.1). Nil pointer fields mean Rust's None.
type SeriesEntry struct {
	ExpectedIntervalNs *uint64
	Min                *float64
	Max                *float64
	Monotonic          *bool
	Sign               *int8
	MaxStep            *float64
	LagBudgetNs        *uint64
	// ColdFlags are the hazards the cold path asserts for this series.
	ColdFlags uint16
	// ColdValidUntilNs: cold flags are valid while arrival < this.
	// NoTime means never valid.
	ColdValidUntilNs int64
}

// ThresholdTable is the immutable, versioned table (SPEC.md §7.1).
type ThresholdTable struct {
	Version                   uint16
	WindowNs                  uint64
	Budget                    uint32
	GlobalBudget              uint32
	SampleKeep                uint32
	MissingFactor             uint32
	InfrequentFactor          uint32
	ColdValid                 bool
	DefaultExpectedIntervalNs uint64
	// Series keeps lookup deterministic; a Go map is the counterpart of the
	// Rust BTreeMap (lookup is by exact key, order never observable).
	Series map[uint64]SeriesEntry
}

// NewThresholdTable builds the default table with the given version.
func NewThresholdTable(version uint16) *ThresholdTable {
	return &ThresholdTable{
		Version:                   version,
		WindowNs:                  DefaultWindowNs,
		Budget:                    DefaultBudget,
		GlobalBudget:              DefaultGlobalBudget,
		SampleKeep:                DefaultSampleKeep,
		MissingFactor:             DefaultMissingFactor,
		InfrequentFactor:          DefaultInfrequentFactor,
		ColdValid:                 false,
		DefaultExpectedIntervalNs: DefaultExpectedIntervalNs,
		Series:                    make(map[uint64]SeriesEntry),
	}
}

// HasSeries reports whether the table has an entry for the series id.
func (t *ThresholdTable) HasSeries(seriesID uint64) bool {
	_, ok := t.Series[seriesID]
	return ok
}

// Entry returns the per-series entry, if any.
func (t *ThresholdTable) Entry(seriesID uint64) (SeriesEntry, bool) {
	e, ok := t.Series[seriesID]
	return e, ok
}

// EffectiveConfig is the resolved configuration for one series (SPEC.md §4).
type EffectiveConfig struct {
	ExpectedIntervalNs uint64
	Min                float64
	Max                float64
	Monotonic          bool
	Sign               int8
	MaxStep            *float64
	LagBudgetNs        uint64
	ColdFlags          uint16
	ColdValidUntilNs   int64
	HasEntry           bool
}

// Effective resolves the effective per-series configuration: table entry
// fields where present, else the table-wide defaults (SPEC.md §4, §7.2).
func (t *ThresholdTable) Effective(seriesID uint64) EffectiveConfig {
	e, ok := t.Entry(seriesID)
	expected := t.DefaultExpectedIntervalNs
	if ok && e.ExpectedIntervalNs != nil {
		expected = *e.ExpectedIntervalNs
	}
	lagBudget := satMulU(expected, 3)
	if ok && e.LagBudgetNs != nil {
		lagBudget = *e.LagBudgetNs
	}
	eff := EffectiveConfig{
		ExpectedIntervalNs: expected,
		Min:                math.Inf(-1),
		Max:                math.Inf(1),
		Monotonic:          false,
		Sign:               0,
		MaxStep:            nil,
		LagBudgetNs:        lagBudget,
		ColdFlags:          0,
		ColdValidUntilNs:   NoTime,
		HasEntry:           ok,
	}
	if ok {
		if e.Min != nil {
			eff.Min = *e.Min
		}
		if e.Max != nil {
			eff.Max = *e.Max
		}
		if e.Monotonic != nil {
			eff.Monotonic = *e.Monotonic
		}
		if e.Sign != nil {
			eff.Sign = *e.Sign
		}
		if e.MaxStep != nil {
			ms := *e.MaxStep
			eff.MaxStep = &ms
		}
		eff.ColdFlags = e.ColdFlags
		eff.ColdValidUntilNs = e.ColdValidUntilNs
	}
	return eff
}
