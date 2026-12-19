// Package processor is the OpenTelemetry Collector processor that wraps the Go hot path
// (ADR 3). It reads metric datapoints, runs them through plausibility/core and attaches the
// 16-byte verdict to each datapoint as OTLP attributes.
package processor

import (
	"fmt"
	"time"

	core "plausibility/core"

	"go.opentelemetry.io/collector/component"
)

// Config is the processor configuration. Durations are written as Go duration strings
// ("1s", "500ms"). Every series uses the same thresholds: per-metric tables belong to the
// cold path (ADR 8) and are not part of this processor yet.
type Config struct {
	// WindowNs is the spike-ladder window (SPEC 4 engine). Default 1s.
	Window time.Duration `mapstructure:"window"`
	// GlobalBudget is the arrivals per window across all series. Default 1000.
	GlobalBudget uint32 `mapstructure:"global_budget"`
	// MaxSeries caps live series state. Beyond it datapoints pass with UNCHECKED. Default 1024.
	MaxSeries int `mapstructure:"max_series"`

	// Per-series thresholds (SPEC 4).
	ExpectedInterval time.Duration `mapstructure:"expected_interval"`
	StaleFactor      uint32        `mapstructure:"stale_factor"`
	InfrequentFactor uint32        `mapstructure:"infrequent_factor"`
	Min              *float64      `mapstructure:"min"`
	Max              *float64      `mapstructure:"max"`
	Nonneg           bool          `mapstructure:"nonneg"`
	Counter          bool          `mapstructure:"counter"`
	MaxStep          *float64      `mapstructure:"max_step"`
	MaxLag           time.Duration `mapstructure:"max_lag"`
	Budget           uint32        `mapstructure:"budget"`
	SampleKeep       uint32        `mapstructure:"sample_keep"`
}

var _ component.Config = (*Config)(nil)

// DefaultConfig returns the SPEC 4 defaults as a processor configuration.
func DefaultConfig() *Config {
	d := core.DefaultSeriesConfig()
	e := core.DefaultEngineConfig()
	return &Config{
		Window:           time.Duration(e.WindowNs),
		GlobalBudget:     e.GlobalBudget,
		MaxSeries:        e.MaxSeries,
		ExpectedInterval: time.Duration(d.ExpectedIntervalNs),
		StaleFactor:      d.StaleFactor,
		InfrequentFactor: d.InfrequentFactor,
		Budget:           d.Budget,
		SampleKeep:       d.SampleKeep,
		MaxLag:           time.Duration(d.MaxLagNs),
	}
}

// Validate checks the configuration against the SPEC 4 and 6.2 rules.
func (c *Config) Validate() error {
	if _, err := c.engine(); err != nil {
		return err
	}
	if _, err := c.series(); err != nil {
		return err
	}
	return nil
}

func (c *Config) engine() (core.EngineConfig, error) {
	e := core.EngineConfig{
		WindowNs:     int64(c.Window),
		GlobalBudget: c.GlobalBudget,
		MaxSeries:    c.MaxSeries,
	}
	if err := e.Validate(); err != nil {
		return e, err
	}
	return e, nil
}

func (c *Config) series() (core.SeriesConfig, error) {
	s := core.DefaultSeriesConfig()
	s.ExpectedIntervalNs = int64(c.ExpectedInterval)
	s.StaleFactor = c.StaleFactor
	s.InfrequentFactor = c.InfrequentFactor
	s.Nonneg = c.Nonneg
	s.Counter = c.Counter
	s.MaxLagNs = int64(c.MaxLag)
	s.Budget = c.Budget
	s.SampleKeep = c.SampleKeep
	if c.Min != nil {
		s.Min = *c.Min
	}
	if c.Max != nil {
		s.Max = *c.Max
	}
	if c.MaxStep != nil {
		s.MaxStep = *c.MaxStep
	}
	if err := s.Validate(); err != nil {
		return s, fmt.Errorf("series thresholds: %w", err)
	}
	return s, nil
}
