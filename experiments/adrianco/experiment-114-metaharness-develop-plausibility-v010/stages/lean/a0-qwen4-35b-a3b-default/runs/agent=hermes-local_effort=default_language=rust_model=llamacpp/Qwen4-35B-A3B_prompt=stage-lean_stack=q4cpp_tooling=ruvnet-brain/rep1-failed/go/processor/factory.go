package processor

import (
	"context"

	"go.opentelemetry.io/collector/component"
	"go.opentelemetry.io/collector/consumer"
	"go.opentelemetry.io/collector/processor"
)

// TypeName is the component type in Collector configuration: `plausibility:`.
const TypeName = "plausibility"

// NewFactory returns the Collector factory for the plausibility processor.
func NewFactory() processor.Factory {
	return processor.NewFactory(
		component.MustNewType(TypeName),
		func() component.Config { return DefaultConfig() },
		processor.WithMetrics(createMetrics, component.StabilityLevelDevelopment),
	)
}

func createMetrics(_ context.Context, set processor.Settings, cfg component.Config, next consumer.Metrics) (processor.Metrics, error) {
	c, ok := cfg.(*Config)
	if !ok {
		return nil, errBadConfig
	}
	return newMetricsProcessor(set, c, next)
}
