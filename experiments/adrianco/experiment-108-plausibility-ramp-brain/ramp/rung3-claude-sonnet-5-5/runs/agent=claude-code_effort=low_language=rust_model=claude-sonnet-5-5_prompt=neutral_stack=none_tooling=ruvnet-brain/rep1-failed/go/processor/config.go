// Package plausibilityprocessor is the Collector processor wrapping the native
// Go hot path (ADR 3). It attaches the ADR 2 verdict attributes to metric data
// points and log records.
package plausibilityprocessor

import (
	"fmt"
	"time"

	"plausibility/core"
)

// Config is the processor configuration.
type Config struct {
	Window            time.Duration `mapstructure:"window"`
	Budget            uint64        `mapstructure:"budget"`
	GlobalBudget      uint64        `mapstructure:"global_budget"`
	SampleKeep        uint64        `mapstructure:"sample_keep"`
	MaxSeries         int           `mapstructure:"max_series"`
	ThresholdVersion  uint16        `mapstructure:"threshold_version"`
	ExpectedInterval  time.Duration `mapstructure:"expected_interval"`
	LagLimit          time.Duration `mapstructure:"lag_limit"`
	MaxStep           float64       `mapstructure:"max_step"`
	Min               float64       `mapstructure:"min"`
	Max               float64       `mapstructure:"max"`
	MonotonicSuffixes []string      `mapstructure:"monotonic_suffixes"`
}

func defaultConfig() *Config {
	d := core.DefaultConfig()
	return &Config{Window: time.Second, Budget: d.Budget, GlobalBudget: d.GlobalBudget, SampleKeep: d.SampleKeep,
		MaxSeries: d.MaxSeries, ThresholdVersion: d.ThresholdVersion, Min: d.DefaultSeries.Min, Max: d.DefaultSeries.Max,
		MonotonicSuffixes: []string{"_total"}}
}

// Validate implements component.ConfigValidator.
func (c *Config) Validate() error {
	if c.Window <= 0 {
		return fmt.Errorf("window must be positive")
	}
	if c.MaxSeries < 0 {
		return fmt.Errorf("max_series must not be negative")
	}
	return nil
}

func (c *Config) coreConfig() core.Config {
	cc := core.DefaultConfig()
	cc.WindowNs = c.Window.Nanoseconds()
	cc.Budget, cc.GlobalBudget, cc.SampleKeep = c.Budget, c.GlobalBudget, c.SampleKeep
	cc.MaxSeries, cc.ThresholdVersion = c.MaxSeries, c.ThresholdVersion
	cc.DefaultSeries = core.SeriesConfig{ExpectedIntervalNs: c.ExpectedInterval.Nanoseconds(), Min: c.Min, Max: c.Max,
		MaxStep: c.MaxStep, LagLimitNs: c.LagLimit.Nanoseconds()}
	return cc
}
