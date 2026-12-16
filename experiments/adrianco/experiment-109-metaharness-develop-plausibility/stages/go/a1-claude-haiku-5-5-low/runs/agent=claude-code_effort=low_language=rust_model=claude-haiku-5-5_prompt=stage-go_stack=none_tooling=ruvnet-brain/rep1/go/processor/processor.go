package processor

import (
	"context"
	"errors"
	"sort"
	"strings"
	"sync"
	"time"

	"go.opentelemetry.io/collector/component"
	"go.opentelemetry.io/collector/consumer"
	"go.opentelemetry.io/collector/pdata/pcommon"
	"go.opentelemetry.io/collector/pdata/pmetric"
	"go.opentelemetry.io/collector/processor"

	"plausibility/core"
)

// Attribute names written on every judged data point (SPEC.md 2.2; ADR 2).
const (
	AttrConfidence       = "plausibility.confidence"
	AttrAction           = "plausibility.action"
	AttrFlags            = "plausibility.flags"
	AttrHazards          = "plausibility.hazards"
	AttrRung             = "plausibility.rung"
	AttrSuppressed       = "plausibility.suppressed"
	AttrLagMs            = "plausibility.lag_ms"
	AttrThresholdVersion = "plausibility.threshold_version"
)

var errInvalidConfig = errors.New("invalid plausibility processor config")

// metricsProcessor annotates numeric data points (gauge and sum) with their verdict.
// Other metric types pass through unchanged. Points are never dropped: the verdict is
// advisory, and the actions dedup, summarise and sample are reported as the rung in
// force, not applied to the stream (see README, "Not yet in the Go processor").
type metricsProcessor struct {
	next consumer.Metrics
	cfg  *Config

	mu      sync.Mutex
	filter  *core.Filter
	clock   func() time.Time
	missing uint64 // staleness verdicts fired by Tick; they have no data point to annotate
}

var _ processor.Metrics = (*metricsProcessor)(nil)

func newMetricsProcessor(set processor.Settings, cfg *Config, next consumer.Metrics) (*metricsProcessor, error) {
	if err := cfg.Validate(); err != nil {
		return nil, err
	}
	table := core.DefaultTable()
	table.DefaultSeries.ExpectedIntervalNs = cfg.ExpectedInterval.Nanoseconds()
	return &metricsProcessor{
		next:   next,
		cfg:    cfg,
		filter: core.NewFilter(table, cfg.MaxSeries),
		clock:  time.Now,
	}, nil
}

// Capabilities reports that the processor modifies the data it receives.
func (p *metricsProcessor) Capabilities() consumer.Capabilities {
	return consumer.Capabilities{MutatesData: true}
}

// Start implements component.Component.
func (p *metricsProcessor) Start(context.Context, component.Host) error { return nil }

// Shutdown implements component.Component.
func (p *metricsProcessor) Shutdown(context.Context) error { return nil }

// MissingFired is the number of staleness verdicts raised so far.
func (p *metricsProcessor) MissingFired() uint64 {
	p.mu.Lock()
	defer p.mu.Unlock()
	return p.missing
}

// ConsumeMetrics judges every numeric data point and forwards the batch.
func (p *metricsProcessor) ConsumeMetrics(ctx context.Context, md pmetric.Metrics) error {
	p.mu.Lock()
	arrival := p.clock().UnixNano()
	rms := md.ResourceMetrics()
	for i := 0; i < rms.Len(); i++ {
		rm := rms.At(i)
		resKey := attrKey(rm.Resource().Attributes())
		sms := rm.ScopeMetrics()
		for j := 0; j < sms.Len(); j++ {
			ms := sms.At(j).Metrics()
			for k := 0; k < ms.Len(); k++ {
				m := ms.At(k)
				switch m.Type() {
				case pmetric.MetricTypeGauge:
					p.judgePoints(m.Name(), resKey, false, m.Gauge().DataPoints(), arrival)
				case pmetric.MetricTypeSum:
					p.judgePoints(m.Name(), resKey, m.Sum().IsMonotonic(), m.Sum().DataPoints(), arrival)
				}
			}
		}
	}
	p.filter.Tick(arrival, func(r *core.Record) {
		if r.Kind == core.KindMissing {
			p.missing++
		}
	})
	p.mu.Unlock()
	return p.next.ConsumeMetrics(ctx, md)
}

// judgePoints runs the hot path over each point and annotates it in place.
func (p *metricsProcessor) judgePoints(name, resKey string, monotonic bool, dps pmetric.NumberDataPointSlice, arrival int64) {
	for i := 0; i < dps.Len(); i++ {
		dp := dps.At(i)
		if dp.ValueType() == pmetric.NumberDataPointValueTypeEmpty {
			continue
		}
		var value float64
		if dp.ValueType() == pmetric.NumberDataPointValueTypeInt {
			value = float64(dp.IntValue())
		} else {
			value = dp.DoubleValue()
		}
		key := name + "|" + resKey + "|" + attrKey(dp.Attributes())
		id := core.SeriesID(key)
		if !p.filter.Contains(id) {
			cfg := p.filter.Table().DefaultSeries
			if monotonic {
				cfg.Kind = core.KindCounter
				cfg.Min = 0
			}
			p.filter.Register(id, cfg)
		}
		event := arrival
		if ts := dp.Timestamp(); ts != 0 {
			event = int64(ts)
		}
		s := core.Sample{Series: id, EventNs: event, ArrivalNs: arrival, Value: value}
		var verdict *core.Record
		p.filter.Observe(&s, func(r *core.Record) {
			if r.Kind == core.KindSampleRecord && r.Series == id {
				c := *r
				verdict = &c
			}
		})
		if verdict != nil {
			annotate(dp.Attributes(), verdict.Verdict)
		}
	}
}

// annotate writes the verdict as attributes on a data point.
func annotate(attrs pcommon.Map, v core.Verdict) {
	attrs.PutInt(AttrConfidence, int64(v.Confidence))
	attrs.PutStr(AttrAction, v.Action.String())
	attrs.PutInt(AttrFlags, int64(v.Flags))
	attrs.PutStr(AttrHazards, hazardNames(v.Flags))
	attrs.PutStr(AttrRung, v.Rung.String())
	attrs.PutInt(AttrSuppressed, int64(v.Suppressed))
	attrs.PutInt(AttrLagMs, int64(v.LagMs))
	attrs.PutInt(AttrThresholdVersion, int64(v.ThresholdVersion))
}

// hazardNames lists the names of the set flags, comma separated.
func hazardNames(f uint16) string {
	var names []string
	for bit := range core.FlagNames {
		if f&(1<<bit) != 0 {
			names = append(names, core.FlagNames[bit])
		}
	}
	return strings.Join(names, ",")
}

// attrKey is a canonical, sorted rendering of an attribute map, used in series keys.
func attrKey(m pcommon.Map) string {
	pairs := make([]string, 0, m.Len())
	m.Range(func(k string, v pcommon.Value) bool {
		pairs = append(pairs, k+"="+v.AsString())
		return true
	})
	sort.Strings(pairs)
	return strings.Join(pairs, "\x1f")
}
