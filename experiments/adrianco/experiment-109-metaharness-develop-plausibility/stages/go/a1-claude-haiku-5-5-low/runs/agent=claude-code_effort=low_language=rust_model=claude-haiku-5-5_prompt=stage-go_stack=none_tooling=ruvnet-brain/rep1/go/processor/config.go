// Package processor is the `plausibility` OpenTelemetry Collector processor. It runs
// the native Go hot path (package core) over every numeric metric data point and
// annotates the point with its verdict as OTLP attributes (ADR 3).
package processor

import (
	"errors"
	"time"

	"go.opentelemetry.io/collector/component"
)

// Config is the processor configuration.
type Config struct {
	// MaxSeries bounds the number of tracked series (ADR 7). Beyond it, points are
	// annotated as unchecked and nothing is kept for them.
	MaxSeries int `mapstructure:"max_series"`
	// ExpectedInterval is the nominal interval between points of a series. It sets the
	// staleness deadline (3 intervals) and the infrequent-sample threshold (2 intervals).
	ExpectedInterval time.Duration `mapstructure:"expected_interval"`
}

var _ component.Config = (*Config)(nil)

// DefaultConfig is the configuration used when none is given.
func DefaultConfig() *Config {
	return &Config{MaxSeries: 10_000, ExpectedInterval: 10 * time.Second}
}

// Validate checks the configuration.
func (c *Config) Validate() error {
	if c.MaxSeries <= 0 {
		return errors.New("max_series must be positive")
	}
	if c.ExpectedInterval <= 0 {
		return errors.New("expected_interval must be positive")
	}
	return nil
}
