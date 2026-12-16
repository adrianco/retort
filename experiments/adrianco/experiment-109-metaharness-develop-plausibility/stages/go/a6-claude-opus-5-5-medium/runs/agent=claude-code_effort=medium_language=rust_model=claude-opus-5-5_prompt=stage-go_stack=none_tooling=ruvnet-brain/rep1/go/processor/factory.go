// Package plausibilityprocessor is the `plausibility` OpenTelemetry Collector
// processor (ADR 3): it runs the native Go hot path (plausibility/go/core) over metric
// data points and log records and attaches each verdict as OTLP attributes (ADR 2).
package plausibilityprocessor

import (
	"context"

	"go.opentelemetry.io/collector/component"
	"go.opentelemetry.io/collector/consumer"
	"go.opentelemetry.io/collector/processor"
	"go.opentelemetry.io/collector/processor/processorhelper"
)

// TypeStr is the component type.
const TypeStr = "plausibility"

var componentType = component.MustNewType(TypeStr)

// NewFactory returns the processor factory.
func NewFactory() processor.Factory {
	return processor.NewFactory(
		componentType,
		func() component.Config { return createDefaultConfig() },
		processor.WithMetrics(createMetrics, component.StabilityLevelDevelopment),
		processor.WithLogs(createLogs, component.StabilityLevelDevelopment),
	)
}

var mutates = processorhelper.WithCapabilities(consumer.Capabilities{MutatesData: true})

func createMetrics(ctx context.Context, set processor.Settings, cfg component.Config, next consumer.Metrics) (processor.Metrics, error) {
	p := newMetricsProcessor(cfg.(*Config), set.Logger, next)
	return processorhelper.NewMetrics(ctx, set, cfg, next, p.processMetrics,
		mutates, processorhelper.WithStart(p.start), processorhelper.WithShutdown(p.shutdown))
}

func createLogs(ctx context.Context, set processor.Settings, cfg component.Config, next consumer.Logs) (processor.Logs, error) {
	p := newLogsProcessor(cfg.(*Config), set.Logger, next)
	return processorhelper.NewLogs(ctx, set, cfg, next, p.processLogs,
		mutates, processorhelper.WithStart(p.start), processorhelper.WithShutdown(p.shutdown))
}
