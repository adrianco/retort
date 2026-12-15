// Package plausibilityprocessor is an OpenTelemetry Collector metrics processor that attaches
// a plausibility verdict to every data point (ADR 3). It wraps the native Go hot path in
// plausibility/core. Verdicts are written as plausibility.* attributes (ADR 2).
package plausibilityprocessor

import (
	"time"

	"go.opentelemetry.io/collector/component"
	"go.opentelemetry.io/collector/processor"

	"plausibility/core"
)

// Type is the component type name used in collector configuration.
var Type = component.MustNewType("plausibility")

// Config is the processor configuration. Zero values fall back to the SPEC.md defaults.
type Config struct {
	Window       time.Duration `mapstructure:"window"`
	Budget       uint32        `mapstructure:"budget"`
	GlobalBudget uint32        `mapstructure:"global_budget"`
	SampleKeep   uint32        `mapstructure:"sample_keep"`
	MaxSeries    int           `mapstructure:"max_series"`
	Interval     time.Duration `mapstructure:"interval"`
	MissingAfter time.Duration `mapstructure:"missing_after"`
	MaxLag       time.Duration `mapstructure:"max_lag"`
}

func defaultConfig() component.Config {
	return &Config{}
}

// coreConfig maps the collector configuration onto the hot-path thresholds.
func (c *Config) coreConfig() core.Config {
	cc := core.DefaultConfig()
	if c.Window > 0 {
		cc.WindowNs = c.Window.Nanoseconds()
	}
	if c.Budget > 0 {
		cc.Budget = c.Budget
	}
	if c.GlobalBudget > 0 {
		cc.GlobalBudget = c.GlobalBudget
	}
	if c.SampleKeep > 0 {
		cc.SampleKeep = c.SampleKeep
	}
	if c.MaxSeries > 0 {
		cc.MaxSeries = c.MaxSeries
	}
	if c.Interval > 0 {
		cc.IntervalNs = c.Interval.Nanoseconds()
	}
	if c.MissingAfter > 0 {
		cc.MissingAfterNs = c.MissingAfter.Nanoseconds()
	}
	if c.MaxLag > 0 {
		cc.MaxLagNs = c.MaxLag.Nanoseconds()
	}
	return cc
}

// NewFactory returns the processor factory for the Collector builder (ocb).
func NewFactory() processor.Factory {
	return processor.NewFactory(
		Type,
		defaultConfig,
		processor.WithMetrics(createMetrics, component.StabilityLevelDevelopment),
	)
}
