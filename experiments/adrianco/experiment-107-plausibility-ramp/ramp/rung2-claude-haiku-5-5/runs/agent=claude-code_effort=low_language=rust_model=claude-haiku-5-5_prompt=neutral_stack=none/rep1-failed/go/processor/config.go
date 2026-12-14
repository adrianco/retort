// Package plausprocessor is the OpenTelemetry Collector processor wrapping the Go
// hot path (ADR 3). Version 1 handles OTLP metrics of gauge and sum data points
// with number values; other data is passed through unchanged.
package plausprocessor

import (
	"time"

	"go.opentelemetry.io/collector/component"

	"plausibility/core"
)

// Config is the processor configuration. Durations are written as Go duration
// strings in collector YAML, for example "1s".
type Config struct {
	MaxSeries        int           `mapstructure:"max_series"`
	Window           time.Duration `mapstructure:"window"`
	Budget           uint64        `mapstructure:"budget"`
	GlobalBudget     uint64        `mapstructure:"global_budget"`
	SampleKeep       uint64        `mapstructure:"sample_keep"`
	GapMult          int64         `mapstructure:"gap_mult"`
	ExpectedInterval time.Duration `mapstructure:"expected_interval"`
	ThresholdVersion uint16        `mapstructure:"threshold_version"`
}

var _ component.Config = (*Config)(nil)

// DefaultConfig returns the SPEC section 7 defaults with no expected interval
// (so missing updates are not reported until one is configured).
func DefaultConfig() *Config {
	d := core.DefaultConfig()
	return &Config{
		MaxSeries:        d.MaxSeries,
		Window:           time.Duration(d.WindowNs),
		Budget:           d.Budget,
		GlobalBudget:     d.GlobalBudget,
		SampleKeep:       d.SampleKeep,
		GapMult:          d.GapMult,
		ThresholdVersion: d.ThresholdVersion,
	}
}

// Validate checks the configuration against the core rules.
func (c *Config) Validate() error {
	return c.coreConfig().Validate()
}

func (c *Config) coreConfig() core.Config {
	cfg := core.DefaultConfig()
	cfg.MaxSeries = c.MaxSeries
	cfg.WindowNs = int64(c.Window)
	cfg.Budget = c.Budget
	cfg.GlobalBudget = c.GlobalBudget
	cfg.SampleKeep = c.SampleKeep
	cfg.GapMult = c.GapMult
	cfg.ThresholdVersion = c.ThresholdVersion
	return cfg
}
