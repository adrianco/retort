// Package plausibilityprocessor is the `plausibility` OpenTelemetry Collector processor
// (ADR 3). It runs the native Go hot path (plausibility/core, no cgo) over every gauge
// and sum data point and emits the verdict of each output record as OTLP attributes.
package plausibilityprocessor

import (
	"errors"
	"fmt"
	"time"

	"plausibility/core"
)

// SeriesRule holds the thresholds for a metric (SPEC.md 4.2). Zero values take the defaults.
type SeriesRule struct {
	// Kind is "gauge" or "counter"; empty infers counter for cumulative monotonic sums.
	Kind             string        `mapstructure:"kind"`
	ExpectedInterval time.Duration `mapstructure:"expected_interval"`
	Min              *float64      `mapstructure:"min"`
	Max              *float64      `mapstructure:"max"`
	MaxStep          *float64      `mapstructure:"max_step"`
	MaxLag           time.Duration `mapstructure:"max_lag"`
	MaxSkew          time.Duration `mapstructure:"max_skew"`
	Budget           uint32        `mapstructure:"budget"`
}

// TableConfig holds the global threshold table (SPEC.md 4.1).
type TableConfig struct {
	Version          uint16        `mapstructure:"version"`
	Window           time.Duration `mapstructure:"window"`
	GlobalBudget     uint32        `mapstructure:"global_budget"`
	SampleKeep       uint32        `mapstructure:"sample_keep"`
	MissingFactor    int64         `mapstructure:"missing_factor"`
	InfrequentFactor int64         `mapstructure:"infrequent_factor"`
}

// Config of the processor.
type Config struct {
	// MaxSeries bounds the state (ADR 7); further series fail open as UNCHECKED.
	MaxSeries int `mapstructure:"max_series"`
	// TickInterval is how often staleness deadlines are checked (0 disables the ticker).
	TickInterval time.Duration `mapstructure:"tick_interval"`
	// SeqAttribute names an integer data point attribute carrying a source sequence
	// number; it is excluded from the series identity.
	SeqAttribute string                `mapstructure:"seq_attribute"`
	Table        TableConfig           `mapstructure:"table"`
	Default      SeriesRule            `mapstructure:"default"`
	Metrics      map[string]SeriesRule `mapstructure:"metrics"`
}

func createDefaultConfig() *Config {
	t := core.DefaultTable()
	return &Config{
		MaxSeries:    100_000,
		TickInterval: time.Second,
		SeqAttribute: "plausibility.seq",
		Table: TableConfig{Version: t.Version, Window: time.Duration(t.WindowNs), GlobalBudget: t.GlobalBudget,
			SampleKeep: t.SampleKeep, MissingFactor: t.MissingFactor, InfrequentFactor: t.InfrequentFactor},
		Default: SeriesRule{ExpectedInterval: 10 * time.Second, MaxLag: 2 * time.Second, MaxSkew: time.Second},
	}
}

// Validate checks the configuration.
func (c *Config) Validate() error {
	var errs []error
	if c.MaxSeries <= 0 {
		errs = append(errs, errors.New("max_series must be > 0"))
	}
	if c.Table.Window <= 0 {
		errs = append(errs, errors.New("table.window must be > 0"))
	}
	if c.TickInterval < 0 {
		errs = append(errs, errors.New("tick_interval must be >= 0"))
	}
	check := func(name string, r SeriesRule) {
		if r.Kind != "" && r.Kind != "gauge" && r.Kind != "counter" {
			errs = append(errs, fmt.Errorf("%s: kind must be gauge or counter", name))
		}
		if r.ExpectedInterval < 0 {
			errs = append(errs, fmt.Errorf("%s: expected_interval must be >= 0", name))
		}
	}
	check("default", c.Default)
	for n, r := range c.Metrics {
		check("metrics."+n, r)
	}
	return errors.Join(errs...)
}

func (c *Config) table() core.ThresholdTable {
	t := core.DefaultTable()
	t.Version = c.Table.Version
	t.WindowNs = int64(c.Table.Window)
	t.GlobalBudget = c.Table.GlobalBudget
	t.SampleKeep = c.Table.SampleKeep
	t.MissingFactor = c.Table.MissingFactor
	t.InfrequentFactor = c.Table.InfrequentFactor
	return t
}

// seriesConfig resolves the thresholds of a metric: per-metric rule over default rule
// over the SPEC defaults.
func (c *Config) seriesConfig(metric string, monotonicCumulative bool) core.SeriesConfig {
	sc := core.DefaultGauge()
	apply := func(r SeriesRule) {
		if k, ok := core.ParseKind(r.Kind); ok {
			sc.Kind = k
		}
		if r.ExpectedInterval > 0 {
			sc.ExpectedIntervalNs = int64(r.ExpectedInterval)
		}
		if r.Min != nil {
			sc.Min = *r.Min
		}
		if r.Max != nil {
			sc.Max = *r.Max
		}
		if r.MaxStep != nil {
			sc.MaxStep = *r.MaxStep
		}
		if r.MaxLag > 0 {
			sc.MaxLagNs = int64(r.MaxLag)
		}
		if r.MaxSkew > 0 {
			sc.MaxSkewNs = int64(r.MaxSkew)
		}
		if r.Budget > 0 {
			sc.Budget = r.Budget
		}
	}
	apply(c.Default)
	rule, ok := c.Metrics[metric]
	if ok {
		apply(rule)
	}
	// Kind precedence: metric rule, default rule, else inferred from the OTLP type.
	if (!ok || rule.Kind == "") && c.Default.Kind == "" {
		sc.Kind = core.Gauge
		if monotonicCumulative {
			sc.Kind = core.Counter
		}
	}
	return sc
}
