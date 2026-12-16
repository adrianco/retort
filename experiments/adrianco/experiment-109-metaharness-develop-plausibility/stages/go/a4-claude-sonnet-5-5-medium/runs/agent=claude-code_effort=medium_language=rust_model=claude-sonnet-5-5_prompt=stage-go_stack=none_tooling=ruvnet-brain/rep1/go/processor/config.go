package plausibility

import (
	"errors"
	"fmt"
	"time"

	"go.opentelemetry.io/collector/component"
)

// TypeStr is the component type used in Collector configuration.
const TypeStr = "plausibility"

// Type is the component type.
var Type = component.MustNewType(TypeStr)

// SeriesRule gives thresholds to every metric with the given name. Unset (nil) fields keep
// the defaults of SPEC.md 4.2; Kind defaults from the OTLP type (monotonic Sum = counter).
type SeriesRule struct {
	Metric           string         `mapstructure:"metric"`
	Kind             string         `mapstructure:"kind"`
	ExpectedInterval time.Duration  `mapstructure:"expected_interval"`
	Min              *float64       `mapstructure:"min"`
	Max              *float64       `mapstructure:"max"`
	MaxStep          *float64       `mapstructure:"max_step"`
	MaxLag           *time.Duration `mapstructure:"max_lag"`
	MaxSkew          *time.Duration `mapstructure:"max_skew"`
	Budget           uint32         `mapstructure:"budget"`
}

// Config is the processor configuration. Zero values select SPEC.md 4.1 defaults.
type Config struct {
	// MaxSeries bounds hot-path state (ADR 7). Samples of further series pass unchecked.
	MaxSeries        int           `mapstructure:"max_series"`
	Window           time.Duration `mapstructure:"window"`
	GlobalBudget     uint32        `mapstructure:"global_budget"`
	SampleKeep       *uint32       `mapstructure:"sample_keep"`
	MissingFactor    int64         `mapstructure:"missing_factor"`
	InfrequentFactor int64         `mapstructure:"infrequent_factor"`
	ThresholdVersion uint16        `mapstructure:"threshold_version"`
	// ColdMode is "disabled" (agent tier) or "required" (gateway tier).
	ColdMode string `mapstructure:"cold_mode"`
	// TickInterval is how often the processor advances stream time to detect missing
	// series when no data arrives. 0 disables the timer (Tick still runs per batch).
	TickInterval time.Duration `mapstructure:"tick_interval"`
	// Series lists per-metric thresholds.
	Series []SeriesRule `mapstructure:"series"`
}

func defaultConfig() component.Config {
	return &Config{MaxSeries: 100_000, TickInterval: time.Second}
}

// Validate implements xconfmap.Validator.
func (c *Config) Validate() error {
	if c.MaxSeries <= 0 {
		return errors.New("max_series must be positive")
	}
	if c.Window < 0 || c.TickInterval < 0 {
		return errors.New("window and tick_interval must not be negative")
	}
	switch c.ColdMode {
	case "", "disabled", "required":
	default:
		return fmt.Errorf("cold_mode must be disabled or required, got %q", c.ColdMode)
	}
	for i, r := range c.Series {
		if r.Metric == "" {
			return fmt.Errorf("series[%d]: metric is required", i)
		}
		switch r.Kind {
		case "", "gauge", "counter":
		default:
			return fmt.Errorf("series[%d]: kind must be gauge or counter", i)
		}
	}
	return nil
}
