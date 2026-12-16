// Package plausibility is the OpenTelemetry Collector processor that runs the Plausibility
// hot path (go/core) over metric data points and attaches the 16-byte verdict as OTLP
// attributes (ADR 3).
package plausibility

import (
	"context"

	"go.opentelemetry.io/collector/component"
	"go.opentelemetry.io/collector/consumer"
	"go.opentelemetry.io/collector/processor"
)

// NewFactory returns the processor factory for use in a Collector build.
func NewFactory() processor.Factory {
	return processor.NewFactory(Type, defaultConfig,
		processor.WithMetrics(createMetrics, component.StabilityLevelDevelopment))
}

func createMetrics(_ context.Context, _ processor.Settings, cfg component.Config, next consumer.Metrics) (processor.Metrics, error) {
	return newProcessor(cfg.(*Config), next, nil)
}
