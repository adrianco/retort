package plausibilityprocessor

import (
	"context"
	"regexp"
	"strings"

	"go.opentelemetry.io/collector/component"
	"go.opentelemetry.io/collector/consumer"
	"go.opentelemetry.io/collector/pdata/pcommon"
	"go.opentelemetry.io/collector/pdata/plog"
	"go.opentelemetry.io/collector/pdata/pmetric"
	"go.opentelemetry.io/collector/processor"
	"go.opentelemetry.io/collector/processor/processorhelper"

	"plausibility/core"
)

// Type is the component type of the processor.
var Type = component.MustNewType("plausibility")

// NewFactory returns the processor factory.
func NewFactory() processor.Factory {
	return processor.NewFactory(Type, func() component.Config { return defaultConfig() },
		processor.WithMetrics(createMetrics, component.StabilityLevelDevelopment),
		processor.WithLogs(createLogs, component.StabilityLevelDevelopment))
}

func createMetrics(ctx context.Context, set processor.Settings, cfg component.Config, next consumer.Metrics) (processor.Metrics, error) {
	e := newEngine(cfg.(*Config), nil)
	return processorhelper.NewMetrics(ctx, set, cfg, next, e.processMetrics, processorhelper.WithCapabilities(consumer.Capabilities{MutatesData: true}))
}

func createLogs(ctx context.Context, set processor.Settings, cfg component.Config, next consumer.Logs) (processor.Logs, error) {
	e := newEngine(cfg.(*Config), nil)
	return processorhelper.NewLogs(ctx, set, cfg, next, e.processLogs, processorhelper.WithCapabilities(consumer.Capabilities{MutatesData: true}))
}

func numberValue(dp pmetric.NumberDataPoint) float64 {
	if dp.ValueType() == pmetric.NumberDataPointValueTypeInt {
		return float64(dp.IntValue())
	}
	return dp.DoubleValue()
}

// processMetrics annotates gauge and sum data points. Points absorbed by the
// spike ladder are removed and represented by a later run or summary point.
func (e *engine) processMetrics(_ context.Context, md pmetric.Metrics) (pmetric.Metrics, error) {
	e.mu.Lock()
	defer e.mu.Unlock()
	arrival := e.now().UnixNano()
	names := map[uint64]string{}
	attrs := map[uint64]pcommon.Map{}
	var extras []core.Record

	handle := func(name string, mono bool, res string, dps pmetric.NumberDataPointSlice) {
		dps.RemoveIf(func(dp pmetric.NumberDataPoint) bool {
			id := seriesID(res, name, attrKey(dp.Attributes()))
			names[id] = name
			if _, ok := attrs[id]; !ok {
				m := pcommon.NewMap()
				dp.Attributes().CopyTo(m)
				attrs[id] = m
			}
			s := core.Sample{Series: id, T: int64(dp.Timestamp()), A: arrival, V: numberValue(dp)}
			if s.T == 0 {
				s.T = arrival
			}
			o, failed := e.observe(id, mono, s)
			extras = append(extras, o.extras...)
			switch {
			case failed:
				setUnchecked(dp.Attributes())
				return false
			case o.immediate == nil:
				return true // absorbed; its run or summary is emitted later
			}
			setVerdict(dp.Attributes(), o.immediate.Verdict)
			return false
		})
	}
	rms := md.ResourceMetrics()
	for i := 0; i < rms.Len(); i++ {
		res := attrKey(rms.At(i).Resource().Attributes())
		sms := rms.At(i).ScopeMetrics()
		for j := 0; j < sms.Len(); j++ {
			ms := sms.At(j).Metrics()
			for k := 0; k < ms.Len(); k++ {
				m := ms.At(k)
				switch m.Type() {
				case pmetric.MetricTypeGauge:
					handle(m.Name(), false, res, m.Gauge().DataPoints())
				case pmetric.MetricTypeSum:
					handle(m.Name(), m.Sum().IsMonotonic() || e.isMonotonic(m.Name()), res, m.Sum().DataPoints())
				}
			}
		}
	}
	extras = append(extras, e.tick()...)
	if len(extras) > 0 {
		sm := md.ResourceMetrics().AppendEmpty().ScopeMetrics().AppendEmpty()
		sm.Scope().SetName("plausibility")
		for _, r := range extras {
			m := sm.Metrics().AppendEmpty()
			name := names[r.Series]
			if name == "" {
				name = "plausibility.record"
			}
			m.SetName(name)
			dp := m.SetEmptyGauge().DataPoints().AppendEmpty()
			if a, ok := attrs[r.Series]; ok {
				a.CopyTo(dp.Attributes())
			}
			dp.SetDoubleValue(r.V)
			dp.SetTimestamp(pcommon.Timestamp(r.T1))
			if r.Kind == core.KindSummary {
				dp.Attributes().PutDouble("plausibility.sum", r.Sum)
				dp.Attributes().PutDouble("plausibility.min", r.Min)
				dp.Attributes().PutDouble("plausibility.max", r.Max)
			}
			dp.Attributes().PutStr("plausibility.kind", r.Kind.Name())
			setVerdict(dp.Attributes(), r.Verdict)
		}
	}
	return md, nil
}

var digits = regexp.MustCompile(`[0-9a-fA-F-]{6,}|[0-9]+`)

// logTemplate collapses variable parts so floods of similar messages share a
// series (exact-template deduplication; similarity clustering is cold path).
func logTemplate(body string) string { return digits.ReplaceAllString(body, "<*>") }

// processLogs treats each template (with severity) as a series whose value is 1
// per record, so the ladder deduplicates and samples log floods and reports the
// suppressed counts as attributes of the surviving record.
func (e *engine) processLogs(_ context.Context, ld plog.Logs) (plog.Logs, error) {
	e.mu.Lock()
	defer e.mu.Unlock()
	arrival := e.now().UnixNano()
	var extras []core.Record
	tmpl := map[uint64]string{}
	rls := ld.ResourceLogs()
	for i := 0; i < rls.Len(); i++ {
		res := attrKey(rls.At(i).Resource().Attributes())
		sls := rls.At(i).ScopeLogs()
		for j := 0; j < sls.Len(); j++ {
			sls.At(j).LogRecords().RemoveIf(func(lr plog.LogRecord) bool {
				t := logTemplate(lr.Body().AsString())
				id := seriesID(res, lr.SeverityText(), t)
				tmpl[id] = t
				ts := int64(lr.Timestamp())
				if ts == 0 {
					ts = arrival
				}
				// Identical consecutive records share a value so rung 1 can collapse them.
				o, failed := e.observe(id, false, core.Sample{Series: id, T: ts, A: arrival, V: 1})
				extras = append(extras, o.extras...)
				switch {
				case failed:
					setUnchecked(lr.Attributes())
					return false
				case o.immediate == nil:
					return true
				}
				setVerdict(lr.Attributes(), o.immediate.Verdict)
				return false
			})
		}
	}
	extras = append(extras, e.tick()...)
	if len(extras) > 0 {
		sl := ld.ResourceLogs().AppendEmpty().ScopeLogs().AppendEmpty()
		sl.Scope().SetName("plausibility")
		for _, r := range extras {
			lr := sl.LogRecords().AppendEmpty()
			lr.Body().SetStr(strings.TrimSpace(tmpl[r.Series]))
			lr.SetTimestamp(pcommon.Timestamp(r.T1))
			lr.Attributes().PutStr("plausibility.kind", r.Kind.Name())
			setVerdict(lr.Attributes(), r.Verdict)
		}
	}
	return ld, nil
}
