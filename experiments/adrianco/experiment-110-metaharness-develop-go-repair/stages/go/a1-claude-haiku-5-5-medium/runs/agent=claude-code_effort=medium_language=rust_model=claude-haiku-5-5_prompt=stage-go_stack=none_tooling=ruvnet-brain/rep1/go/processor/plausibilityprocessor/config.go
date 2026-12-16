// Package plausibilityprocessor is an OpenTelemetry Collector metrics processor that
// judges every numeric data point with the native Go hot path (ADR 3) and emits the
// verdict as OTLP attributes (ADR 2).
package plausibilityprocessor

import (
	"errors"
	"time"

	"go.opentelemetry.io/collector/component"

	core "plausibility/core"
)

// Config is the processor configuration. Durations are Go duration strings in YAML.
// The values set the default series thresholds and the global ladder parameters of
// the threshold table (SPEC.md section 4); they are applied to every series.
type Config struct {
	// MaxSeries bounds the number of tracked series (ADR 7). Samples beyond it fail
	// open: they are passed with the UNCHECKED flag.
	MaxSeries int `mapstructure:"max_series"`
	// Window is the ladder and global window (SPEC 4.1, default 1s).
	Window time.Duration `mapstructure:"window"`
	// ExpectedInterval is the nominal sampling interval of every series (default 10s).
	ExpectedInterval time.Duration `mapstructure:"expected_interval"`
	// MaxLag is the event-to-arrival lag above which DELAYED is set (default 2s).
	MaxLag time.Duration `mapstructure:"max_lag"`
	// SampleKeep keeps 1 in N samples at the sample rung (default 10).
	SampleKeep uint32 `mapstructure:"sample_keep"`
	// GlobalBudget is the sample budget per window across all series (default 100000).
	GlobalBudget uint32 `mapstructure:"global_budget"`
}

var _ component.Config = (*Config)(nil)

// Type is the component type name used in collector configuration.
var Type = component.MustNewType("plausibility")

func createDefaultConfig() component.Config {
	d := core.DefaultTable()
	return &Config{
		MaxSeries:        1024,
		Window:           time.Duration(d.WindowNs),
		ExpectedInterval: time.Duration(d.DefaultSeries.ExpectedIntervalNs),
		MaxLag:           time.Duration(d.DefaultSeries.MaxLagNs),
		SampleKeep:       d.SampleKeep,
		GlobalBudget:     d.GlobalBudget,
	}
}

// Validate rejects settings the hot path cannot run with.
func (c *Config) Validate() error {
	switch {
	case c.MaxSeries <= 0:
		return errors.New("max_series must be positive")
	case c.Window <= 0:
		return errors.New("window must be positive")
	case c.ExpectedInterval <= 0:
		return errors.New("expected_interval must be positive")
	case c.MaxLag < 0:
		return errors.New("max_lag must not be negative")
	}
	return nil
}

// threshold builds the threshold table for the filter from the configuration.
func (c *Config) threshold() core.ThresholdTable {
	t := core.DefaultTable()
	t.WindowNs = int64(c.Window)
	t.SampleKeep = c.SampleKeep
	t.GlobalBudget = c.GlobalBudget
	t.DefaultSeries.ExpectedIntervalNs = int64(c.ExpectedInterval)
	t.DefaultSeries.MaxLagNs = int64(c.MaxLag)
	return t
}
