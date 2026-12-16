package plausibilityprocessor

import (
	"context"

	"go.opentelemetry.io/collector/component"
	"go.opentelemetry.io/collector/consumer"
	"go.opentelemetry.io/collector/processor"
)

// TypeStr is the component type.
const TypeStr = "plausibility"

// NewFactory returns the factory of the plausibility processor.
func NewFactory() processor.Factory {
	return processor.NewFactory(component.MustNewType(TypeStr),
		func() component.Config { return createDefaultConfig() },
		processor.WithMetrics(createMetrics, component.StabilityLevelDevelopment))
}

func createMetrics(_ context.Context, set processor.Settings, cfg component.Config, next consumer.Metrics) (processor.Metrics, error) {
	return newProcessor(cfg.(*Config), next, set.Logger, nil), nil
}
