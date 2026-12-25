package processor

import (
	"bufio"
	"context"
	"fmt"
	"os"
	"strings"

	"plausibility.local/plausibility/core"
	"plausibility.local/plausibility/stream"

	"go.opentelemetry.io/collector/component"
	"go.opentelemetry.io/collector/consumer"
	"go.opentelemetry.io/collector/processor"
)

var processorType = component.MustNewType("plausibility")

func NewFactory() processor.Factory {
	return processor.NewFactory(
		processorType,
		func() component.Config {
			return &Config{MaxSeries: 100000, TableVersion: 0, TableFile: ""}
		},
		processor.WithMetrics(func(ctx context.Context, set processor.Settings, cfg component.Config, next consumer.Metrics) (processor.Metrics, error) {
			p, err := newProcessor(cfg)
			if err != nil {
				return nil, err
			}
			p.nextMetrics = next
			return p, nil
		}, component.StabilityLevelAlpha),
		processor.WithLogs(func(ctx context.Context, set processor.Settings, cfg component.Config, next consumer.Logs) (processor.Logs, error) {
			p, err := newProcessor(cfg)
			if err != nil {
				return nil, err
			}
			p.nextLogs = next
			return p, nil
		}, component.StabilityLevelAlpha),
	)
}

func newProcessor(cfg component.Config) (*plausibilityProcessor, error) {
	c, ok := cfg.(*Config)
	if !ok {
		return nil, fmt.Errorf("invalid config type %T", cfg)
	}
	if err := c.Validate(); err != nil {
		return nil, err
	}
	table := core.DefaultTable(c.TableVersion)
	if c.TableFile != "" {
		t, err := loadTableFile(c.TableFile)
		if err != nil {
			return nil, err
		}
		table = t
	}
	filter := core.New(table, c.MaxSeries)
	return &plausibilityProcessor{
		filter:         filter,
		seqs:           map[uint64]uint64{},
		metricLastSeen: map[uint64]*lastSeenMetric{},
		logLastSeen:    map[uint64]*lastSeenLog{},
	}, nil
}

func loadTableFile(path string) (*core.Table, error) {
	f, err := os.Open(path)
	if err != nil {
		return nil, fmt.Errorf("reading table_file %q: %w", path, err)
	}
	defer f.Close()
	var first string
	sc := bufio.NewScanner(f)
	for sc.Scan() {
		line := strings.TrimSpace(sc.Text())
		if line == "" || strings.HasPrefix(line, "#") {
			continue
		}
		first = line
		break
	}
	if err := sc.Err(); err != nil {
		return nil, fmt.Errorf("reading table_file %q: %w", path, err)
	}
	if first == "" {
		return nil, fmt.Errorf("table_file %q: no non-blank, non-comment line", path)
	}
	item, err := stream.ParseItem(first)
	if err != nil {
		return nil, fmt.Errorf("table_file %q: %w", path, err)
	}
	if item.Kind != stream.ItemTable || item.Table == nil {
		return nil, fmt.Errorf("table_file %q: first line must be a table item", path)
	}
	t, err := item.Table.Build()
	if err != nil {
		return nil, fmt.Errorf("table_file %q: %w", path, err)
	}
	return t, nil
}
