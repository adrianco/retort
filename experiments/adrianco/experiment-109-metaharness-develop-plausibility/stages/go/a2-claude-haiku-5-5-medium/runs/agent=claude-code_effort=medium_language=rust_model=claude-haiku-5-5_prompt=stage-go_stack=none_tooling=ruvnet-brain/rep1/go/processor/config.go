// Package processor is the `plausibility` OpenTelemetry Collector processor (ADR 3).
//
// It judges every OTLP number data point (gauges, and sums as counters or gauges) with
// the native Go hot path, and emits the verdict as `plausibility.*` data point
// attributes (ADR 2). Under the spike ladder (ADR 6) it replaces runs of samples with
// run and summary data points, and drops samples at the `sample` rung, as designed.
package processor

import (
	"errors"
	"fmt"
	"time"

	"go.opentelemetry.io/collector/component"
)

// Config is the processor configuration. Durations use Go syntax (e.g. "1s").
type Config struct {
	// MaxSeries bounds the number of series with state; further series pass with
	// the `plausibility.flags` UNCHECKED bit set (ADR 7). Required.
	MaxSeries int `mapstructure:"max_series"`
	// TickInterval is how often the processor checks for missing series (hazard 1)
	// when no data arrives.
	TickInterval time.Duration `mapstructure:"tick_interval"`
	// Window is the ladder window (SPEC.md 4.1, window_ns).
	Window time.Duration `mapstructure:"window"`
	// ExpectedInterval is the nominal interval of every series (SPEC.md 4.2).
	ExpectedInterval time.Duration `mapstructure:"expected_interval"`
	// MaxLag is the event-to-arrival lag above which a sample is DELAYED.
	MaxLag time.Duration `mapstructure:"max_lag"`
	// MaxSkew is how far arrival may precede the event time before CORRUPTED.
	MaxSkew time.Duration `mapstructure:"max_skew"`
	// GlobalBudget is the samples per window across all series before TOO_RAPID.
	GlobalBudget uint32 `mapstructure:"global_budget"`
	// SampleKeep keeps 1 in N samples at the `sample` rung.
	SampleKeep uint32 `mapstructure:"sample_keep"`
}

func defaultConfig() *Config {
	return &Config{
		MaxSeries:        100_000,
		TickInterval:     time.Second,
		Window:           time.Second,
		ExpectedInterval: 10 * time.Second,
		MaxLag:           2 * time.Second,
		MaxSkew:          time.Second,
		GlobalBudget:     100_000,
		SampleKeep:       10,
	}
}

// Validate implements component.ConfigValidator.
func (c *Config) Validate() error {
	var errs []error
	if c.MaxSeries <= 0 {
		errs = append(errs, errors.New("max_series must be positive"))
	}
	for name, d := range map[string]time.Duration{
		"tick_interval":     c.TickInterval,
		"window":            c.Window,
		"expected_interval": c.ExpectedInterval,
		"max_lag":           c.MaxLag,
		"max_skew":          c.MaxSkew,
	} {
		if d <= 0 {
			errs = append(errs, fmt.Errorf("%s must be positive", name))
		}
	}
	return errors.Join(errs...)
}

var _ component.Config = (*Config)(nil)
