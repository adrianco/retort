package plausibilityprocessor

import (
	"context"

	"go.opentelemetry.io/collector/component"
	"go.opentelemetry.io/collector/consumer"
	"go.opentelemetry.io/collector/pdata/pcommon"
	"go.opentelemetry.io/collector/pdata/pmetric"
	"go.uber.org/zap"

	"plausibility/go/core"
)

// metricTemplate is the OTLP context of a metric series, copied when first seen.
type metricTemplate struct {
	resource     pcommon.Resource
	scopeName    string
	scopeVersion string
	name, desc   string
	unit         string
	typ          pmetric.MetricType
	temporality  pmetric.AggregationTemporality
	monotonic    bool
	attrs        pcommon.Map
}

type metricsProcessor struct {
	cfg  *Config
	e    *engine[*metricTemplate]
	next consumer.Metrics
}

func newMetricsProcessor(cfg *Config, logger *zap.Logger, next consumer.Metrics) *metricsProcessor {
	p := &metricsProcessor{cfg: cfg, e: newEngine[*metricTemplate](cfg, logger), next: next}
	p.e.emit = func(ctx context.Context, recs []core.Record, tpls []*metricTemplate) {
		md := pmetric.NewMetrics()
		for i := range recs {
			p.appendRecord(md, &recs[i], tpls[i])
		}
		if err := p.next.ConsumeMetrics(ctx, md); err != nil {
			p.e.logger.Warn("plausibility: emitting closed records failed", zap.Error(err))
		}
	}
	return p
}

func (p *metricsProcessor) start(context.Context, component.Host) error {
	p.e.start(nil)
	return nil
}

func (p *metricsProcessor) shutdown(ctx context.Context) error {
	p.e.shutdown(ctx)
	return nil
}

// appendRecord adds a record that closed apart from its own sample (run, summary,
// missing) as a new data point with its series' resource, scope, metric and attributes.
// Runs and summaries carry the last value; missing points carry the OTLP
// "no recorded value" flag at the deadline.
func (p *metricsProcessor) appendRecord(md pmetric.Metrics, r *core.Record, t *metricTemplate) {
	rm := md.ResourceMetrics().AppendEmpty()
	t.resource.CopyTo(rm.Resource())
	sm := rm.ScopeMetrics().AppendEmpty()
	sm.Scope().SetName(t.scopeName)
	sm.Scope().SetVersion(t.scopeVersion)
	m := sm.Metrics().AppendEmpty()
	m.SetName(t.name)
	m.SetDescription(t.desc)
	m.SetUnit(t.unit)
	var dp pmetric.NumberDataPoint
	if t.typ == pmetric.MetricTypeSum {
		s := m.SetEmptySum()
		s.SetAggregationTemporality(t.temporality)
		s.SetIsMonotonic(t.monotonic)
		dp = s.DataPoints().AppendEmpty()
	} else {
		dp = m.SetEmptyGauge().DataPoints().AppendEmpty()
	}
	t.attrs.CopyTo(dp.Attributes())
	if r.Kind == core.KindMissing {
		dp.SetStartTimestamp(pcommon.Timestamp(r.EventNs)) // last event seen: the gap is [start, deadline]
		dp.SetTimestamp(pcommon.Timestamp(r.TFirstNs))
		dp.SetFlags(pmetric.DefaultDataPointFlags.WithNoRecordedValue(true))
	} else {
		dp.SetStartTimestamp(pcommon.Timestamp(r.TFirstNs))
		dp.SetTimestamp(pcommon.Timestamp(r.EventNs))
		dp.SetDoubleValue(r.Value)
	}
	putVerdict(dp.Attributes(), r, p.cfg.WireVerdict)
}

type closed struct {
	rec core.Record
	tpl *metricTemplate
}

// processMetrics judges every gauge and sum data point. A point keeps its place and
// gains the verdict attributes, or is removed when the spike ladder absorbs it into a
// run, summary or dropped aggregate; aggregates that close, and missing records, are
// appended as new data points. Histograms and summaries pass through unjudged.
func (p *metricsProcessor) processMetrics(_ context.Context, md pmetric.Metrics) (pmetric.Metrics, error) {
	e := p.e
	now := e.now()
	e.mu.Lock()
	defer e.mu.Unlock()

	var extra []closed
	addClosed := func(recs []core.Record) {
		rs, ts := e.templatesFor(recs, nil)
		for i := range rs {
			extra = append(extra, closed{rs[i], ts[i]})
		}
	}
	if p.cfg.TickOnBatch {
		addClosed(e.tickLocked(now))
	}

	rms := md.ResourceMetrics()
	for i := 0; i < rms.Len(); i++ {
		rm := rms.At(i)
		res := rm.Resource()
		sms := rm.ScopeMetrics()
		for j := 0; j < sms.Len(); j++ {
			sm := sms.At(j)
			sm.Metrics().RemoveIf(func(m pmetric.Metric) bool {
				var dps pmetric.NumberDataPointSlice
				auto := core.KindGauge
				switch m.Type() {
				case pmetric.MetricTypeGauge:
					dps = m.Gauge().DataPoints()
				case pmetric.MetricTypeSum:
					dps = m.Sum().DataPoints()
					if m.Sum().IsMonotonic() && m.Sum().AggregationTemporality() == pmetric.AggregationTemporalityCumulative {
						auto = core.KindCounter
					}
				default:
					return false
				}
				had := dps.Len()
				dps.RemoveIf(func(dp pmetric.NumberDataPoint) bool {
					return !p.judge(dp, m, sm, res, auto, now, &extra)
				})
				return had > 0 && dps.Len() == 0
			})
		}
	}
	for k := range extra {
		p.appendRecord(md, &extra[k].rec, extra[k].tpl)
	}
	return md, nil
}

// judge runs one data point through the core and reports whether it stays.
func (p *metricsProcessor) judge(dp pmetric.NumberDataPoint, m pmetric.Metric, sm pmetric.ScopeMetrics,
	res pcommon.Resource, auto core.Kind, now int64, extra *[]closed) bool {
	if dp.Flags().NoRecordedValue() {
		return true // an upstream staleness marker, not a sample
	}
	e := p.e
	id := core.SeriesID(SeriesName(m.Name(), res.Attributes(), dp.Attributes()))
	e.ensure(id, func() core.SeriesConfig { return p.cfg.metricConfig(m.Name(), auto) }, func() *metricTemplate {
		t := &metricTemplate{
			resource: pcommon.NewResource(), scopeName: sm.Scope().Name(), scopeVersion: sm.Scope().Version(),
			name: m.Name(), desc: m.Description(), unit: m.Unit(), typ: m.Type(), attrs: pcommon.NewMap(),
		}
		res.CopyTo(t.resource)
		dp.Attributes().CopyTo(t.attrs)
		stripPlausibility(t.attrs)
		if m.Type() == pmetric.MetricTypeSum {
			t.temporality = m.Sum().AggregationTemporality()
			t.monotonic = m.Sum().IsMonotonic()
		}
		return t
	})

	s := core.Sample{Series: id, EventNs: int64(dp.Timestamp()), ArrivalNs: now}
	if s.EventNs == 0 {
		s.EventNs = now
	}
	if dp.ValueType() == pmetric.NumberDataPointValueTypeInt {
		s.Value = float64(dp.IntValue())
	} else {
		s.Value = dp.DoubleValue()
	}
	if a := p.cfg.SequenceAttribute; a != "" {
		if v, ok := dp.Attributes().Get(a); ok && v.Type() == pcommon.ValueTypeInt {
			s.HasSeq, s.Seq = true, uint64(v.Int())
		}
	}

	recs, ok := e.observe(&s)
	if !ok {
		u := uncheckedRecord(e.table.Version, &e.table.Penalties)
		putVerdict(dp.Attributes(), &u, p.cfg.WireVerdict)
		return true
	}
	keep := false
	for k := range recs {
		r := &recs[k]
		if r.Kind == core.KindSample {
			putVerdict(dp.Attributes(), r, p.cfg.WireVerdict)
			keep = true
		} else if t, ok := e.templates[r.Series]; ok {
			*extra = append(*extra, closed{*r, t})
		}
	}
	return keep
}
