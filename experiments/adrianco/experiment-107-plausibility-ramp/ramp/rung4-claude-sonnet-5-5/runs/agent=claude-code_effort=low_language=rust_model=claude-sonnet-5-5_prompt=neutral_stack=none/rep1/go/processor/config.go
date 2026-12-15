package plausibilityprocessor

import (
	"errors"
	"time"

	"github.com/plausibility/plausibility/go/core"
)

// Config is the processor configuration (thresholds of SPEC.md).
type Config struct {
	MaxSeries        int           `mapstructure:"max_series"`
	Window           time.Duration `mapstructure:"window"`
	Budget           uint32        `mapstructure:"budget"`
	GlobalBudget     uint32        `mapstructure:"global_budget"`
	SampleKeep       uint32        `mapstructure:"sample_keep"`
	MaxInterval      time.Duration `mapstructure:"max_interval"`
	Stale            time.Duration `mapstructure:"stale"`
	MaxLag           time.Duration `mapstructure:"max_lag"`
	MinValue         float64       `mapstructure:"min_value"`
	MaxValue         float64       `mapstructure:"max_value"`
	MaxStep          float64       `mapstructure:"max_step"`
	ThresholdVersion uint16        `mapstructure:"threshold_version"`
	ColdEnabled      bool          `mapstructure:"cold_enabled"`
}

func defaultConfig() *Config {
	d := core.DefaultConfig()
	return &Config{
		MaxSeries: d.MaxSeries, Window: time.Duration(d.WindowNs), Budget: d.Budget, GlobalBudget: d.GlobalBudget,
		SampleKeep: d.SampleKeep, MaxInterval: time.Duration(d.MaxIntervalNs), Stale: time.Duration(d.StaleNs),
		MaxLag: time.Duration(d.MaxLagNs), MinValue: d.MinValue, MaxValue: d.MaxValue, MaxStep: d.MaxStep,
		ThresholdVersion: d.ThresholdVersion,
	}
}

// Validate implements component.ConfigValidator.
func (c *Config) Validate() error {
	if c.MaxSeries < 1 {
		return errors.New("max_series must be >= 1")
	}
	if c.Window <= 0 || c.MaxInterval <= 0 || c.Stale <= 0 || c.MaxLag <= 0 {
		return errors.New("window, max_interval, stale and max_lag must be positive")
	}
	if c.Budget == 0 || c.SampleKeep == 0 {
		return errors.New("budget and sample_keep must be >= 1")
	}
	return nil
}

func (c *Config) toCore() core.Config {
	return core.Config{
		MaxSeries: c.MaxSeries, WindowNs: int64(c.Window), Budget: c.Budget, GlobalBudget: c.GlobalBudget,
		SampleKeep: c.SampleKeep, MaxIntervalNs: int64(c.MaxInterval), StaleNs: int64(c.Stale), MaxLagNs: int64(c.MaxLag),
		MinValue: c.MinValue, MaxValue: c.MaxValue, MaxStep: c.MaxStep, ThresholdVersion: c.ThresholdVersion,
		ColdEnabled: c.ColdEnabled,
	}
}
