package plausibility

import (
	"errors"
	"fmt"
	"math"
	"time"

	"github.com/plausibility/plausibility/go/core"
)

// SeriesSettings overrides the per-series thresholds for the metric of the given name
// (SPEC.md 4.2). Unset fields keep the `defaults` value.
type SeriesSettings struct {
	Kind             string         `mapstructure:"kind"` // "gauge" or "counter"; default: derived from the OTLP metric type
	ExpectedInterval *time.Duration `mapstructure:"expected_interval"`
	Min              *float64       `mapstructure:"min"`
	Max              *float64       `mapstructure:"max"`
	MaxStep          *float64       `mapstructure:"max_step"`
	MaxLag           *time.Duration `mapstructure:"max_lag"`
	MaxSkew          *time.Duration `mapstructure:"max_skew"`
	Budget           uint32         `mapstructure:"budget"`
}

// Config is the processor configuration. Zero values select the SPEC.md 4.1 defaults.
type Config struct {
	// MaxSeries bounds the per-series state (ADR 7). Series beyond it pass through UNCHECKED.
	MaxSeries int `mapstructure:"max_series"`
	// TickInterval is how often the processor advances stream time to detect `missing`
	// series and close aggregates. 0 disables the background ticker.
	TickInterval time.Duration `mapstructure:"tick_interval"`

	ThresholdVersion uint16        `mapstructure:"threshold_version"`
	Window           time.Duration `mapstructure:"window"`
	GlobalBudget     uint32        `mapstructure:"global_budget"`
	SampleKeep       uint32        `mapstructure:"sample_keep"`
	MissingFactor    int64         `mapstructure:"missing_factor"`
	InfrequentFactor int64         `mapstructure:"infrequent_factor"`
	// ColdMode is "disabled" (agent tier) or "required" (gateway tier).
	ColdMode string `mapstructure:"cold_mode"`

	Defaults SeriesSettings            `mapstructure:"defaults"`
	Series   map[string]SeriesSettings `mapstructure:"series"`
}

// DefaultConfig returns the default configuration.
func DefaultConfig() *Config {
	return &Config{MaxSeries: 10_000, TickInterval: time.Second, ThresholdVersion: 1, Window: time.Second,
		GlobalBudget: 100_000, SampleKeep: 10, MissingFactor: 3, InfrequentFactor: 2, ColdMode: "disabled"}
}

// Validate implements component.ConfigValidator.
func (c *Config) Validate() error {
	if c.MaxSeries <= 0 {
		return errors.New("max_series must be positive")
	}
	if c.Window <= 0 {
		return errors.New("window must be positive")
	}
	if c.TickInterval < 0 {
		return errors.New("tick_interval must not be negative")
	}
	if c.ColdMode != "disabled" && c.ColdMode != "required" {
		return fmt.Errorf("cold_mode must be disabled or required, got %q", c.ColdMode)
	}
	check := func(n string, s SeriesSettings) error {
		if s.Kind != "" && s.Kind != "gauge" && s.Kind != "counter" {
			return fmt.Errorf("%s: kind must be gauge or counter", n)
		}
		if s.ExpectedInterval != nil && *s.ExpectedInterval <= 0 {
			return fmt.Errorf("%s: expected_interval must be positive", n)
		}
		return nil
	}
	if err := check("defaults", c.Defaults); err != nil {
		return err
	}
	for n, s := range c.Series {
		if err := check("series."+n, s); err != nil {
			return err
		}
	}
	return nil
}

// table builds the core threshold table.
func (c *Config) table() core.Table {
	t := core.DefaultTable()
	t.Version = c.ThresholdVersion
	t.WindowNs = c.Window.Nanoseconds()
	t.GlobalBudget = c.GlobalBudget
	t.SampleKeep = c.SampleKeep
	t.MissingFactor = c.MissingFactor
	t.InfrequentFactor = c.InfrequentFactor
	if c.ColdMode == "required" {
		t.ColdMode = core.ColdRequired
	}
	t.DefaultSeriesCfg = c.seriesConfig(c.Defaults, core.DefaultSeries())
	return t
}

func (c *Config) seriesConfig(s SeriesSettings, base core.SeriesConfig) core.SeriesConfig {
	if s.Kind == "counter" {
		base.Kind = core.Counter
	} else if s.Kind == "gauge" {
		base.Kind = core.Gauge
	}
	if s.ExpectedInterval != nil {
		base.ExpectedIntervalNs = s.ExpectedInterval.Nanoseconds()
	}
	if s.Min != nil {
		base.Min = *s.Min
	}
	if s.Max != nil {
		base.Max = *s.Max
	}
	if s.MaxStep != nil {
		base.MaxStep = *s.MaxStep
	}
	if s.MaxLag != nil {
		base.MaxLagNs = s.MaxLag.Nanoseconds()
	}
	if s.MaxSkew != nil {
		base.MaxSkewNs = s.MaxSkew.Nanoseconds()
	}
	if s.Budget > 0 {
		base.Budget = s.Budget
	}
	return base
}

// seriesFor resolves the config of a metric, given the kind implied by its OTLP type.
func (c *Config) seriesFor(metric string, otlpCounter bool) core.SeriesConfig {
	base := core.DefaultSeries()
	if otlpCounter {
		base.Kind = core.Counter
	}
	base = c.seriesConfig(c.Defaults, base)
	if o, ok := c.Series[metric]; ok {
		base = c.seriesConfig(o, base)
	}
	if math.IsNaN(base.Min) || math.IsNaN(base.Max) {
		base.Min, base.Max = math.Inf(-1), math.Inf(1)
	}
	return base
}
