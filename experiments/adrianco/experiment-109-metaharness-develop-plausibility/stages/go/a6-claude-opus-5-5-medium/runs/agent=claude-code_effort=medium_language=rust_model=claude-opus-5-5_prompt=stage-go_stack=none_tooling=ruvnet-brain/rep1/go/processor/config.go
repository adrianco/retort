package plausibilityprocessor

import (
	"errors"
	"fmt"
	"math"
	"time"

	"plausibility/go/core"
)

// Config is the processor configuration. Zero values mean "use the default".
type Config struct {
	// MaxSeries bounds the series state (ADR 7). Beyond it samples pass with UNCHECKED.
	MaxSeries int `mapstructure:"max_series"`
	// Window is the spike-ladder and global-budget window (SPEC.md 4.1).
	Window           time.Duration `mapstructure:"window"`
	GlobalBudget     uint32        `mapstructure:"global_budget"`
	SampleKeep       uint32        `mapstructure:"sample_keep"`
	MissingFactor    int64         `mapstructure:"missing_factor"`
	InfrequentFactor int64         `mapstructure:"infrequent_factor"`
	// ColdMode is "disabled" (agent tier) or "required" (gateway tier, ADR 8).
	ColdMode         string `mapstructure:"cold_mode"`
	ThresholdVersion uint16 `mapstructure:"threshold_version"`
	// Penalties overrides the 12 confidence penalties (SPEC.md 2.3).
	Penalties []uint8 `mapstructure:"penalties"`

	// TickInterval runs the staleness timer in the background, emitting `missing`
	// records and closing pending aggregates between batches. 0 disables the ticker.
	TickInterval time.Duration `mapstructure:"tick_interval"`
	// TickOnBatch also advances the timer at the start of every batch.
	TickOnBatch bool `mapstructure:"tick_on_batch"`
	// SequenceAttribute names an int data-point attribute holding a source sequence
	// number (hazard 5). Attributes named plausibility.* never form part of the series id.
	SequenceAttribute string `mapstructure:"sequence_attribute"`
	// WireVerdict adds the 16-byte verdict (ADR 2) as the bytes attribute plausibility.verdict.
	WireVerdict bool `mapstructure:"wire_verdict"`

	// Defaults apply to every metric series; Metrics overrides them by metric name.
	Defaults SeriesSettings            `mapstructure:"defaults"`
	Metrics  map[string]SeriesSettings `mapstructure:"metrics"`
	Logs     LogsSettings              `mapstructure:"logs"`
}

// SeriesSettings are per-series thresholds (SPEC.md 4.2). Zero values inherit.
type SeriesSettings struct {
	// Kind is "auto" (cumulative monotonic sums are counters, the rest gauges),
	// "gauge" or "counter".
	Kind             string        `mapstructure:"kind"`
	ExpectedInterval time.Duration `mapstructure:"expected_interval"`
	Min              *float64      `mapstructure:"min"`
	Max              *float64      `mapstructure:"max"`
	MaxStep          *float64      `mapstructure:"max_step"`
	MaxLag           time.Duration `mapstructure:"max_lag"`
	MaxSkew          time.Duration `mapstructure:"max_skew"`
	Budget           uint32        `mapstructure:"budget"`
}

// LogsSettings configure the log pipeline. A log series is one exact body per
// resource and severity; identical floods climb the spike ladder.
type LogsSettings struct {
	ExpectedInterval time.Duration `mapstructure:"expected_interval"`
	MaxLag           time.Duration `mapstructure:"max_lag"`
	Budget           uint32        `mapstructure:"budget"`
	// EmitMissing emits `missing` records for silent log series (off by default:
	// silence is normal for most log lines).
	EmitMissing bool `mapstructure:"emit_missing"`
}

func createDefaultConfig() *Config {
	t := core.DefaultTable()
	d := core.DefaultGauge()
	return &Config{
		MaxSeries:         100_000,
		Window:            time.Duration(t.WindowNs),
		GlobalBudget:      t.GlobalBudget,
		SampleKeep:        t.SampleKeep,
		MissingFactor:     t.MissingFactor,
		InfrequentFactor:  t.InfrequentFactor,
		ColdMode:          "disabled",
		ThresholdVersion:  t.Version,
		TickInterval:      time.Second,
		TickOnBatch:       true,
		SequenceAttribute: "plausibility.seq",
		Defaults: SeriesSettings{
			Kind:             "auto",
			ExpectedInterval: time.Duration(d.ExpectedIntervalNs),
			MaxLag:           time.Duration(d.MaxLagNs),
			MaxSkew:          time.Duration(d.MaxSkewNs),
		},
		Logs: LogsSettings{ExpectedInterval: time.Hour, MaxLag: 2 * time.Second},
	}
}

// Validate checks the configuration.
func (c *Config) Validate() error {
	var errs []error
	if c.MaxSeries <= 0 {
		errs = append(errs, errors.New("max_series must be > 0"))
	}
	if c.Window <= 0 {
		errs = append(errs, errors.New("window must be > 0"))
	}
	if c.ColdMode != "" && c.ColdMode != "disabled" && c.ColdMode != "required" {
		errs = append(errs, fmt.Errorf("cold_mode must be disabled or required, not %q", c.ColdMode))
	}
	if len(c.Penalties) != 0 && len(c.Penalties) != 12 {
		errs = append(errs, errors.New("penalties must have 12 entries"))
	}
	if c.TickInterval < 0 {
		errs = append(errs, errors.New("tick_interval must be >= 0"))
	}
	check := func(where string, s SeriesSettings) {
		switch s.Kind {
		case "", "auto", "gauge", "counter":
		default:
			errs = append(errs, fmt.Errorf("%s: kind must be auto, gauge or counter, not %q", where, s.Kind))
		}
		if s.ExpectedInterval < 0 {
			errs = append(errs, fmt.Errorf("%s: expected_interval must be >= 0", where))
		}
		if s.Min != nil && s.Max != nil && *s.Min > *s.Max {
			errs = append(errs, fmt.Errorf("%s: min > max", where))
		}
	}
	check("defaults", c.Defaults)
	for name, s := range c.Metrics {
		check("metrics."+name, s)
	}
	return errors.Join(errs...)
}

// table builds the threshold table.
func (c *Config) table() core.ThresholdTable {
	t := core.DefaultTable()
	t.Version = c.ThresholdVersion
	t.WindowNs = int64(c.Window)
	t.GlobalBudget = c.GlobalBudget
	t.SampleKeep = c.SampleKeep
	t.MissingFactor = c.MissingFactor
	t.InfrequentFactor = c.InfrequentFactor
	if c.ColdMode == "required" {
		t.ColdMode = core.ColdRequired // no cold path yet: results are always expired
	}
	if len(c.Penalties) == 12 {
		copy(t.Penalties[:], c.Penalties)
	}
	return t
}

func overlay(base, o SeriesSettings) SeriesSettings {
	if o.Kind != "" {
		base.Kind = o.Kind
	}
	if o.ExpectedInterval != 0 {
		base.ExpectedInterval = o.ExpectedInterval
	}
	if o.Min != nil {
		base.Min = o.Min
	}
	if o.Max != nil {
		base.Max = o.Max
	}
	if o.MaxStep != nil {
		base.MaxStep = o.MaxStep
	}
	if o.MaxLag != 0 {
		base.MaxLag = o.MaxLag
	}
	if o.MaxSkew != 0 {
		base.MaxSkew = o.MaxSkew
	}
	if o.Budget != 0 {
		base.Budget = o.Budget
	}
	return base
}

// metricConfig is the series config of a metric; auto is the kind implied by its type.
func (c *Config) metricConfig(metric string, auto core.Kind) core.SeriesConfig {
	s := c.Defaults
	if o, ok := c.Metrics[metric]; ok {
		s = overlay(s, o)
	}
	return s.seriesConfig(auto)
}

func (s SeriesSettings) seriesConfig(auto core.Kind) core.SeriesConfig {
	d := core.DefaultGauge()
	cfg := core.SeriesConfig{
		Kind:               auto,
		ExpectedIntervalNs: d.ExpectedIntervalNs,
		Min:                math.Inf(-1),
		Max:                math.Inf(1),
		MaxStep:            math.Inf(1),
		MaxLagNs:           d.MaxLagNs,
		MaxSkewNs:          d.MaxSkewNs,
		Budget:             s.Budget,
	}
	switch s.Kind {
	case "gauge":
		cfg.Kind = core.KindGauge
	case "counter":
		cfg.Kind = core.KindCounter
	}
	if s.ExpectedInterval > 0 {
		cfg.ExpectedIntervalNs = int64(s.ExpectedInterval)
	}
	if s.Min != nil {
		cfg.Min = *s.Min
	}
	if s.Max != nil {
		cfg.Max = *s.Max
	}
	if s.MaxStep != nil {
		cfg.MaxStep = *s.MaxStep
	}
	if s.MaxLag != 0 {
		cfg.MaxLagNs = int64(s.MaxLag)
	}
	if s.MaxSkew != 0 {
		cfg.MaxSkewNs = int64(s.MaxSkew)
	}
	return cfg
}

func (c *Config) logConfig() core.SeriesConfig {
	s := SeriesSettings{Kind: "gauge", ExpectedInterval: c.Logs.ExpectedInterval, MaxLag: c.Logs.MaxLag, Budget: c.Logs.Budget}
	if s.ExpectedInterval <= 0 {
		s.ExpectedInterval = time.Hour
	}
	return s.seriesConfig(core.KindGauge)
}
