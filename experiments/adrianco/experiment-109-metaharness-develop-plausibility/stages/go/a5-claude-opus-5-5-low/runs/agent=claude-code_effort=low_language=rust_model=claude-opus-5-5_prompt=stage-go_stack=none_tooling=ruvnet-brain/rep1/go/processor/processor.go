package plausibilityprocessor

import (
	"context"
	"math"
	"sort"
	"strconv"
	"strings"
	"sync"
	"time"

	"go.opentelemetry.io/collector/component"
	"go.opentelemetry.io/collector/consumer"
	"go.opentelemetry.io/collector/pdata/pcommon"
	"go.opentelemetry.io/collector/pdata/pmetric"
	"go.uber.org/zap"

	"plausibility/core"
)

// OTLP attribute names carrying the verdict (ADR 2, SPEC.md 2.2).
const (
	AttrConfidence       = "plausibility.confidence"
	AttrAction           = "plausibility.action"
	AttrFlags            = "plausibility.flags"
	AttrHazards          = "plausibility.hazards"
	AttrSuppressed       = "plausibility.suppressed"
	AttrLagMs            = "plausibility.lag_ms"
	AttrRung             = "plausibility.rung"
	AttrThresholdVersion = "plausibility.threshold_version"
	AttrFormatVersion    = "plausibility.format_version"
	AttrVerdict          = "plausibility.verdict" // the 16-byte wire record
	AttrRecord           = "plausibility.record"  // sample, run, summary, missing
	AttrSeries           = "plausibility.series"  // series id, decimal string
	AttrCount            = "plausibility.count"
	AttrSum              = "plausibility.sum"
	AttrMin              = "plausibility.min"
	AttrMax              = "plausibility.max"
	AttrTFirst           = "plausibility.t_first_ns"
	AttrTLast            = "plausibility.t_last_ns"
)

// seriesMeta is what the processor needs to rebuild a data point for a record that
// is emitted later than its samples (aggregates, missing).
type seriesMeta struct {
	resKey, scopeKey, metricKey string
	resource                    pcommon.Resource
	scope                       pcommon.InstrumentationScope
	name, desc, unit            string
	isSum, monotonic, isInt     bool
	temporality                 pmetric.AggregationTemporality
	attrs                       pcommon.Map
	start                       pcommon.Timestamp
}

type plausibilityProcessor struct {
	cfg    *Config
	next   consumer.Metrics
	logger *zap.Logger
	clock  func() time.Time

	mu     sync.Mutex
	filter *core.Filter
	series map[uint64]*seriesMeta
	b      *builder // output under construction, valid while mu is held

	stop chan struct{}
	done chan struct{}
}

func newProcessor(cfg *Config, next consumer.Metrics, logger *zap.Logger, clock func() time.Time) *plausibilityProcessor {
	if clock == nil {
		clock = time.Now
	}
	if logger == nil {
		logger = zap.NewNop()
	}
	return &plausibilityProcessor{cfg: cfg, next: next, logger: logger, clock: clock,
		filter: core.NewFilter(cfg.table(), cfg.MaxSeries), series: map[uint64]*seriesMeta{}}
}

func (p *plausibilityProcessor) Capabilities() consumer.Capabilities {
	return consumer.Capabilities{MutatesData: false}
}

func (p *plausibilityProcessor) Start(context.Context, component.Host) error {
	if p.cfg.TickInterval <= 0 {
		return nil
	}
	p.stop, p.done = make(chan struct{}), make(chan struct{})
	go func() {
		defer close(p.done)
		t := time.NewTicker(p.cfg.TickInterval)
		defer t.Stop()
		for {
			select {
			case <-p.stop:
				return
			case <-t.C:
				if err := p.Tick(context.Background(), p.clock()); err != nil {
					p.logger.Warn("sending missing records", zap.Error(err))
				}
			}
		}
	}()
	return nil
}

// Shutdown stops the ticker and flushes every pending aggregate downstream.
func (p *plausibilityProcessor) Shutdown(ctx context.Context) error {
	if p.stop != nil {
		close(p.stop)
		<-p.done
		p.stop = nil
	}
	return p.Flush(ctx)
}

// Emit implements core.Sink: turn a record into a data point in the current output.
func (p *plausibilityProcessor) Emit(r *core.Record) {
	m, ok := p.series[r.Series]
	if !ok {
		return // over-cap series: handled by the caller
	}
	p.b.add(m, r)
}

func (p *plausibilityProcessor) run(ctx context.Context, fn func()) error {
	p.mu.Lock()
	p.b = newBuilder()
	fn()
	out := p.b.md
	p.b = nil
	p.mu.Unlock()
	if out.DataPointCount() == 0 {
		return nil
	}
	return p.next.ConsumeMetrics(ctx, out)
}

// Tick fires staleness deadlines as of now and sends the missing records downstream.
func (p *plausibilityProcessor) Tick(ctx context.Context, now time.Time) error {
	return p.run(ctx, func() { p.filter.Tick(now.UnixNano(), p) })
}

// Flush closes every pending aggregate and sends the records downstream.
func (p *plausibilityProcessor) Flush(ctx context.Context) error {
	return p.run(ctx, func() { p.filter.Flush(p) })
}

func (p *plausibilityProcessor) ConsumeMetrics(ctx context.Context, md pmetric.Metrics) error {
	arrival := p.clock().UnixNano()
	return p.run(ctx, func() {
		rms := md.ResourceMetrics()
		for i := 0; i < rms.Len(); i++ {
			rm := rms.At(i)
			resKey := attrKey(rm.Resource().Attributes(), "")
			sms := rm.ScopeMetrics()
			for j := 0; j < sms.Len(); j++ {
				sm := sms.At(j)
				ms := sm.Metrics()
				for k := 0; k < ms.Len(); k++ {
					m := ms.At(k)
					var dps pmetric.NumberDataPointSlice
					isSum := false
					switch m.Type() {
					case pmetric.MetricTypeGauge:
						dps = m.Gauge().DataPoints()
					case pmetric.MetricTypeSum:
						dps, isSum = m.Sum().DataPoints(), true
					default:
						// Histograms etc. are not judged in this release; pass them through.
						p.b.passthrough(rm, sm, m)
						continue
					}
					for d := 0; d < dps.Len(); d++ {
						p.observe(rm, sm, m, isSum, resKey, dps.At(d), arrival)
					}
				}
			}
		}
	})
}

func (p *plausibilityProcessor) observe(rm pmetric.ResourceMetrics, sm pmetric.ScopeMetrics, m pmetric.Metric,
	isSum bool, resKey string, dp pmetric.NumberDataPoint, arrival int64) {
	name := seriesName(m.Name(), resKey, attrKey(dp.Attributes(), p.cfg.SeqAttribute))
	id := core.SeriesID(name)
	meta, known := p.series[id]
	if !known && p.filter.Stats().Series < uint32(p.cfg.MaxSeries) {
		monoCum := isSum && m.Sum().IsMonotonic() && m.Sum().AggregationTemporality() == pmetric.AggregationTemporalityCumulative
		p.filter.Register(id, p.cfg.seriesConfig(m.Name(), monoCum))
		meta = newMeta(rm, sm, m, isSum, resKey, dp, p.cfg.SeqAttribute)
		p.series[id] = meta
		known = true
	}
	if known {
		meta.start = dp.StartTimestamp()
	}
	s := core.Sample{Series: id, EventNs: int64(dp.Timestamp()), ArrivalNs: arrival, Value: value(dp)}
	if p.cfg.SeqAttribute != "" {
		if v, ok := dp.Attributes().Get(p.cfg.SeqAttribute); ok {
			switch v.Type() {
			case pcommon.ValueTypeInt:
				s.HasSeq, s.Seq = true, uint64(v.Int())
			case pcommon.ValueTypeStr:
				if q, err := strconv.ParseUint(v.Str(), 10, 64); err == nil {
					s.HasSeq, s.Seq = true, q
				}
			}
		}
	}
	if !known {
		// Over the cardinality cap: the core fails open with one UNCHECKED record; keep
		// the original data point and annotate it.
		var rec core.Record
		p.filter.Observe(&s, core.SinkFunc(func(r *core.Record) { rec = *r }))
		p.b.add(newMeta(rm, sm, m, isSum, resKey, dp, p.cfg.SeqAttribute), &rec)
		return
	}
	p.filter.Observe(&s, p)
}

func value(dp pmetric.NumberDataPoint) float64 {
	if dp.ValueType() == pmetric.NumberDataPointValueTypeInt {
		return float64(dp.IntValue())
	}
	return dp.DoubleValue()
}

// attrKey is a canonical rendering of a map (sorted keys), skipping one key.
func attrKey(m pcommon.Map, skip string) string {
	if m.Len() == 0 {
		return ""
	}
	parts := make([]string, 0, m.Len())
	m.Range(func(k string, v pcommon.Value) bool {
		if k != skip {
			parts = append(parts, k+"="+v.AsString())
		}
		return true
	})
	sort.Strings(parts)
	return strings.Join(parts, ",")
}

// seriesName is the series identity: the metric name, followed by resource and data
// point attributes in braces if there are any. The id is FNV-1a of it (SPEC.md 3.1).
func seriesName(metric, resKey, dpKey string) string {
	switch {
	case resKey == "" && dpKey == "":
		return metric
	case resKey == "":
		return metric + "{" + dpKey + "}"
	case dpKey == "":
		return metric + "{" + resKey + "}"
	}
	return metric + "{" + resKey + "," + dpKey + "}"
}

func newMeta(rm pmetric.ResourceMetrics, sm pmetric.ScopeMetrics, m pmetric.Metric, isSum bool, resKey string,
	dp pmetric.NumberDataPoint, seqAttr string) *seriesMeta {
	meta := &seriesMeta{
		resKey: resKey, resource: pcommon.NewResource(), scope: pcommon.NewInstrumentationScope(),
		name: m.Name(), desc: m.Description(), unit: m.Unit(), isSum: isSum,
		isInt: dp.ValueType() == pmetric.NumberDataPointValueTypeInt,
		attrs: pcommon.NewMap(), start: dp.StartTimestamp(),
	}
	rm.Resource().CopyTo(meta.resource)
	sm.Scope().CopyTo(meta.scope)
	dp.Attributes().CopyTo(meta.attrs)
	if seqAttr != "" {
		meta.attrs.Remove(seqAttr)
	}
	if isSum {
		meta.monotonic = m.Sum().IsMonotonic()
		meta.temporality = m.Sum().AggregationTemporality()
	}
	meta.scopeKey = resKey + "|" + sm.Scope().Name() + "|" + sm.Scope().Version()
	typ := "g"
	if isSum {
		typ = "s" + strconv.FormatBool(meta.monotonic) + meta.temporality.String()
	}
	meta.metricKey = meta.scopeKey + "|" + m.Name() + "|" + typ + "|" + m.Unit()
	return meta
}

// builder assembles the output pmetric.Metrics, grouping data points by resource,
// scope and metric.
type builder struct {
	md      pmetric.Metrics
	res     map[string]pmetric.ResourceMetrics
	scopes  map[string]pmetric.ScopeMetrics
	metrics map[string]pmetric.Metric
}

func newBuilder() *builder {
	return &builder{md: pmetric.NewMetrics(), res: map[string]pmetric.ResourceMetrics{},
		scopes: map[string]pmetric.ScopeMetrics{}, metrics: map[string]pmetric.Metric{}}
}

func (b *builder) scope(resKey string, res pcommon.Resource, scopeKey string, sc pcommon.InstrumentationScope) pmetric.ScopeMetrics {
	rm, ok := b.res[resKey]
	if !ok {
		rm = b.md.ResourceMetrics().AppendEmpty()
		res.CopyTo(rm.Resource())
		b.res[resKey] = rm
	}
	sm, ok := b.scopes[scopeKey]
	if !ok {
		sm = rm.ScopeMetrics().AppendEmpty()
		sc.CopyTo(sm.Scope())
		b.scopes[scopeKey] = sm
	}
	return sm
}

func (b *builder) passthrough(rm pmetric.ResourceMetrics, sm pmetric.ScopeMetrics, m pmetric.Metric) {
	resKey := attrKey(rm.Resource().Attributes(), "")
	out := b.scope(resKey, rm.Resource(), resKey+"|"+sm.Scope().Name()+"|"+sm.Scope().Version(), sm.Scope())
	m.CopyTo(out.Metrics().AppendEmpty())
}

func (b *builder) add(meta *seriesMeta, r *core.Record) {
	m, ok := b.metrics[meta.metricKey]
	if !ok {
		sm := b.scope(meta.resKey, meta.resource, meta.scopeKey, meta.scope)
		m = sm.Metrics().AppendEmpty()
		m.SetName(meta.name)
		m.SetDescription(meta.desc)
		m.SetUnit(meta.unit)
		if meta.isSum {
			s := m.SetEmptySum()
			s.SetIsMonotonic(meta.monotonic)
			s.SetAggregationTemporality(meta.temporality)
		} else {
			m.SetEmptyGauge()
		}
		b.metrics[meta.metricKey] = m
	}
	var dp pmetric.NumberDataPoint
	if meta.isSum {
		dp = m.Sum().DataPoints().AppendEmpty()
	} else {
		dp = m.Gauge().DataPoints().AppendEmpty()
	}
	meta.attrs.CopyTo(dp.Attributes())
	dp.SetStartTimestamp(meta.start)
	dp.SetTimestamp(pcommon.Timestamp(r.EventNs))
	if r.Kind == core.KindMissing {
		dp.SetFlags(pmetric.DefaultDataPointFlags.WithNoRecordedValue(true))
		dp.SetDoubleValue(math.NaN())
	} else if meta.isInt && !math.IsNaN(r.Value) && !math.IsInf(r.Value, 0) && r.Value == math.Trunc(r.Value) &&
		math.Abs(r.Value) < 1<<63 {
		dp.SetIntValue(int64(r.Value))
	} else {
		dp.SetDoubleValue(r.Value)
	}
	setVerdictAttrs(dp.Attributes(), r)
}

func setVerdictAttrs(a pcommon.Map, r *core.Record) {
	v := r.Verdict
	a.PutInt(AttrConfidence, int64(v.Confidence))
	a.PutStr(AttrAction, v.Action.String())
	a.PutInt(AttrFlags, int64(v.Flags))
	hz := a.PutEmptySlice(AttrHazards)
	for i := 0; i < 12; i++ {
		if v.Flags&(1<<i) != 0 {
			hz.AppendEmpty().SetStr(core.FlagNames[i])
		}
	}
	a.PutInt(AttrSuppressed, int64(v.Suppressed))
	a.PutInt(AttrLagMs, int64(v.LagMs))
	a.PutStr(AttrRung, v.Rung.String())
	a.PutInt(AttrThresholdVersion, int64(v.ThresholdVersion))
	a.PutInt(AttrFormatVersion, int64(v.FormatVersion))
	wire := v.Bytes()
	a.PutEmptyBytes(AttrVerdict).FromRaw(wire[:])
	a.PutStr(AttrRecord, r.Kind.String())
	a.PutStr(AttrSeries, strconv.FormatUint(r.Series, 10))
	if r.Kind == core.KindRun || r.Kind == core.KindSummary {
		a.PutInt(AttrCount, int64(r.Count))
		a.PutDouble(AttrSum, r.Sum)
		a.PutDouble(AttrMin, r.Min)
		a.PutDouble(AttrMax, r.Max)
		a.PutInt(AttrTFirst, r.TFirstNs)
		a.PutInt(AttrTLast, r.TLastNs)
	}
}
