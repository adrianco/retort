package core

import (
	"errors"
	"math"
)

// EngineConfig holds the engine-wide parameters, fixed for the life of a Filter (SPEC 4).
type EngineConfig struct {
	WindowNs     int64
	GlobalBudget uint32
	MaxSeries    int
}

// DefaultEngineConfig returns the SPEC 4 defaults.
func DefaultEngineConfig() EngineConfig {
	return EngineConfig{WindowNs: 1_000_000_000, GlobalBudget: 1000, MaxSeries: 1024}
}

// Validate checks the engine parameters.
func (e EngineConfig) Validate() error {
	switch {
	case e.WindowNs <= 0:
		return errors.New("invalid configuration: window_ns must be positive")
	case e.GlobalBudget == 0:
		return errors.New("invalid configuration: global_budget must be at least 1")
	case e.MaxSeries <= 0:
		return errors.New("invalid configuration: max_series must be at least 1")
	}
	return nil
}

// SeriesConfig holds per-series thresholds (SPEC 4).
type SeriesConfig struct {
	ExpectedIntervalNs int64
	StaleFactor        uint32
	InfrequentFactor   uint32
	Min                float64
	Max                float64
	Nonneg             bool
	Counter            bool
	MaxStep            float64
	MaxLagNs           int64
	Budget             uint32
	SampleKeep         uint32
}

// DefaultSeriesConfig returns the SPEC 4 defaults.
func DefaultSeriesConfig() SeriesConfig {
	return SeriesConfig{
		ExpectedIntervalNs: 1_000_000_000,
		StaleFactor:        3,
		InfrequentFactor:   2,
		Min:                math.Inf(-1),
		Max:                math.Inf(1),
		MaxStep:            math.Inf(1),
		MaxLagNs:           2_000_000_000,
		Budget:             4,
		SampleKeep:         10,
	}
}

// Validate applies the SPEC 6.2 rules to one configuration.
func (c SeriesConfig) Validate() error {
	switch {
	case c.ExpectedIntervalNs <= 0:
		return errors.New("invalid configuration: expected_interval_ns must be positive")
	case c.StaleFactor == 0 || c.InfrequentFactor == 0:
		return errors.New("invalid configuration: stale_factor and infrequent_factor must be at least 1")
	case c.Budget == 0 || c.SampleKeep == 0:
		return errors.New("invalid configuration: budget and sample_keep must be at least 1")
	case math.IsNaN(c.Min) || math.IsNaN(c.Max) || math.IsNaN(c.MaxStep):
		return errors.New("invalid configuration: bounds must not be NaN")
	case c.Min > c.Max:
		return errors.New("invalid configuration: min must not exceed max")
	case c.MaxStep < 0:
		return errors.New("invalid configuration: max_step must not be negative")
	case c.MaxLagNs < 0:
		return errors.New("invalid configuration: max_lag_ns must not be negative")
	}
	return nil
}

// MaxGapNs is the staleness gap: expected_interval_ns * stale_factor, saturating.
func (c SeriesConfig) MaxGapNs() int64 {
	return satMul(c.ExpectedIntervalNs, int64(c.StaleFactor))
}

// Saturating i64 arithmetic, as Rust's saturating_* methods.

func satAdd(a, b int64) int64 {
	s := a + b
	if b > 0 && s < a {
		return math.MaxInt64
	}
	if b < 0 && s > a {
		return math.MinInt64
	}
	return s
}

func satSub(a, b int64) int64 {
	s := a - b
	if b < 0 && s < a {
		return math.MaxInt64
	}
	if b > 0 && s > a {
		return math.MinInt64
	}
	return s
}

func satMul(a, b int64) int64 {
	if a == 0 || b == 0 {
		return 0
	}
	p := a * b
	if p/b != a || (a == -1 && b == math.MinInt64) || (b == -1 && a == math.MinInt64) {
		if (a < 0) != (b < 0) {
			return math.MinInt64
		}
		return math.MaxInt64
	}
	return p
}

// divEuclid is Rust's i64::div_euclid for a positive divisor.
func divEuclid(a, b int64) int64 {
	q := a / b
	if a%b < 0 {
		if b > 0 {
			q--
		} else {
			q++
		}
	}
	return q
}
