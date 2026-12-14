package plausprocessor

import (
	"context"
	"encoding/json"
	"hash/fnv"
	"math"
	"sync"
	"time"

	"go.opentelemetry.io/collector/component"
	"go.opentelemetry.io/collector/consumer"
	"go.opentelemetry.io/collector/pdata/pcommon"
	"go.opentelemetry.io/collector/pdata/pmetric"
	otelprocessor "go.opentelemetry.io/collector/processor"

	"plausibility/core"
)

// Type is the component type name used in collector configuration.
var Type = component.MustNewType("plausibility")

// NewFactory returns the processor factory for the Collector builder.
func NewFactory() otelprocessor.Factory {
	return otelprocessor.NewFactory(
		Type,
		func() component.Config { return DefaultConfig() },
		otelprocessor.WithMetrics(createMetrics, component.StabilityLevelDevelopment),
	)
}

func createMetrics(_ context.Context, _ otelprocessor.Settings, cfg component.Config, next consumer.Metrics) (otelprocessor.Metrics, error) {
	c := cfg.(*Config)
	if err := c.Validate(); err != nil {
		return nil, err
	}
	return newProcessor(c, next)
}

// template is what the processor remembers about a series so that records
// emitted later (runs, summaries, missing markers) can be written as OTLP.
type template struct {
	resource    pcommon.Map
	resSchema   string
	scopeName   string
	scopeVer    string
	scopeAttrs  pcommon.Map
	scopeSchema string
	name        string
	unit        string
	desc        string
	isSum       bool
	monotonic   bool
	temporality pmetric.AggregationTemporality
	attrs       pcommon.Map
}

func newTemplate(rm pmetric.ResourceMetrics, sm pmetric.ScopeMetrics, m pmetric.Metric, dp pmetric.NumberDataPoint) *template {
	t := &template{
		resource:    pcommon.NewMap(),
		scopeAttrs:  pcommon.NewMap(),
		attrs:       pcommon.NewMap(),
		resSchema:   rm.SchemaUrl(),
		scopeName:   sm.Scope().Name(),
		scopeVer:    sm.Scope().Version(),
		scopeSchema: sm.SchemaUrl(),
		name:        m.Name(),
		unit:        m.Unit(),
		desc:        m.Description(),
		isSum:       m.Type() == pmetric.MetricTypeSum,
	}
	rm.Resource().Attributes().CopyTo(t.resource)
	sm.Scope().Attributes().CopyTo(t.scopeAttrs)
	dp.Attributes().CopyTo(t.attrs)
	if t.isSum {
		t.monotonic = m.Sum().IsMonotonic()
		t.temporality = m.Sum().AggregationTemporality()
	}
	return t
}

// identity hashes everything that distinguishes a series.
func identity(rm pmetric.ResourceMetrics, sm pmetric.ScopeMetrics, m pmetric.Metric, dp pmetric.NumberDataPoint) uint64 {
	h := fnv.New64a()
	write := func(s string) {
		h.Write([]byte(s))
		h.Write([]byte{0})
	}
	raw := func(mp pcommon.Map) string {
		b, _ := json.Marshal(mp.AsRaw()) // map keys are sorted: deterministic
		return string(b)
	}
	write(raw(rm.Resource().Attributes()))
	write(sm.Scope().Name())
	write(m.Name())
	write(raw(dp.Attributes()))
	return h.Sum64()
}

// processor implements otelprocessor.Metrics.
type plausProcessor struct {
	mu        sync.Mutex
	cfg       *Config
	next      consumer.Metrics
	filter    *core.Filter
	templates map[uint64]*template
	maxSeries int
	started   bool
}

var _ otelprocessor.Metrics = (*plausProcessor)(nil)

func newProcessor(c *Config, next consumer.Metrics) (*plausProcessor, error) {
	f, err := core.NewFilter(c.coreConfig())
	if err != nil {
		return nil, err
	}
	return &plausProcessor{
		cfg:       c,
		next:      next,
		filter:    f,
		templates: make(map[uint64]*template),
		maxSeries: c.MaxSeries,
	}, nil
}

func (p *plausProcessor) Start(context.Context, component.Host) error {
	p.started = true
	return nil
}

// Shutdown flushes pending state so that no sample is lost on exit.
func (p *plausProcessor) Shutdown(ctx context.Context) error {
	p.mu.Lock()
	defer p.mu.Unlock()
	out := pmetric.NewMetrics()
	p.filter.Drain(func(r core.Record) { p.appendRecord(out, r, nil) })
	if out.DataPointCount() == 0 {
		return nil
	}
	return p.next.ConsumeMetrics(ctx, out)
}

func (p *plausProcessor) Capabilities() consumer.Capabilities {
	return consumer.Capabilities{MutatesData: false}
}

// ConsumeMetrics judges every gauge and sum data point and forwards the
// records (samples, dedup runs, summaries, missing markers) it produces.
func (p *plausProcessor) ConsumeMetrics(ctx context.Context, md pmetric.Metrics) error {
	p.mu.Lock()
	defer p.mu.Unlock()

	out := pmetric.NewMetrics()
	now := time.Now().UnixNano()
	p.filter.Tick(now, func(r core.Record) { p.appendRecord(out, r, nil) })

	rms := md.ResourceMetrics()
	for i := 0; i < rms.Len(); i++ {
		rm := rms.At(i)
		for j := 0; j < rm.ScopeMetrics().Len(); j++ {
			sm := rm.ScopeMetrics().At(j)
			for k := 0; k < sm.Metrics().Len(); k++ {
				m := sm.Metrics().At(k)
				var points pmetric.NumberDataPointSlice
				switch m.Type() {
				case pmetric.MetricTypeGauge:
					points = m.Gauge().DataPoints()
				case pmetric.MetricTypeSum:
					points = m.Sum().DataPoints()
				default:
					p.passThrough(out, rm, sm, m)
					continue
				}
				for l := 0; l < points.Len(); l++ {
					p.observePoint(now, rm, sm, m, points.At(l), out)
				}
			}
		}
	}
	if out.DataPointCount() == 0 {
		return nil
	}
	return p.next.ConsumeMetrics(ctx, out)
}

func (p *plausProcessor) observePoint(now int64, rm pmetric.ResourceMetrics, sm pmetric.ScopeMetrics, m pmetric.Metric, dp pmetric.NumberDataPoint, out pmetric.Metrics) {
	id := identity(rm, sm, m, dp)
	// The template for this series: stored while the table has room, otherwise
	// transient for this data point only (the filter reports the series UNCHECKED).
	tmpl, stored := p.templates[id]
	if !stored {
		tmpl = newTemplate(rm, sm, m, dp)
		if len(p.templates) < p.maxSeries {
			p.templates[id] = tmpl
			spec := core.DefaultSeriesSpec()
			if tmpl.isSum && tmpl.monotonic {
				spec.Kind = core.Counter
				spec.NonNegative = true
			}
			spec.ExpectedIntervalNs = int64(p.cfg.ExpectedInterval)
			p.filter.Register(id, spec)
		}
	}
	emit := func(r core.Record) {
		t := tmpl
		if stored {
			t = p.templates[r.Series]
		}
		p.appendRecord(out, r, t)
	}

	value := dp.DoubleValue()
	if dp.ValueType() == pmetric.NumberDataPointValueTypeInt {
		value = float64(dp.IntValue())
	}
	eventNs := now
	if ts := dp.Timestamp(); ts != 0 {
		eventNs = int64(ts)
	}
	sample := core.Sample{Series: id, EventNs: eventNs, ArrivalNs: now, Value: value}

	defer func() {
		// Fail open (ADR 7): a panic in the core passes the point through unchecked.
		if r := recover(); r != nil {
			rec := core.Record{Series: id, TimeNs: now, EndNs: now, Value: value, Count: 1, Sum: value, Min: value, Max: value,
				Verdict: core.Verdict{Confidence: core.Confidence(core.FlagUnchecked), Action: core.ActionPass, Flags: core.FlagUnchecked, FormatVersion: core.FormatVersion}}
			p.appendRecord(out, rec, tmpl)
		}
	}()
	p.filter.Observe(sample, emit)
}

// passThrough copies a metric the processor does not judge.
func (p *plausProcessor) passThrough(out pmetric.Metrics, rm pmetric.ResourceMetrics, sm pmetric.ScopeMetrics, m pmetric.Metric) {
	nrm := out.ResourceMetrics().AppendEmpty()
	rm.Resource().CopyTo(nrm.Resource())
	nrm.SetSchemaUrl(rm.SchemaUrl())
	nsm := nrm.ScopeMetrics().AppendEmpty()
	sm.Scope().CopyTo(nsm.Scope())
	nsm.SetSchemaUrl(sm.SchemaUrl())
	m.CopyTo(nsm.Metrics().AppendEmpty())
}

// appendRecord writes one record as a number data point carrying the verdict
// attributes of ADR 2. A record for more than one sample also carries the
// exact summary statistics (count, sum, min, max), which ADR 2 leaves to
// downstream tools; they are attributes so that backends store them unchanged.
func (p *plausProcessor) appendRecord(out pmetric.Metrics, r core.Record, t *template) {
	if t == nil {
		t = p.templates[r.Series]
	}
	if t == nil {
		return // never happens: every emitted series has a template or is transient
	}
	rm := out.ResourceMetrics().AppendEmpty()
	t.resource.CopyTo(rm.Resource().Attributes())
	rm.SetSchemaUrl(t.resSchema)
	sm := rm.ScopeMetrics().AppendEmpty()
	sm.Scope().SetName(t.scopeName)
	sm.Scope().SetVersion(t.scopeVer)
	t.scopeAttrs.CopyTo(sm.Scope().Attributes())
	sm.SetSchemaUrl(t.scopeSchema)
	m := sm.Metrics().AppendEmpty()
	m.SetName(t.name)
	m.SetUnit(t.unit)
	m.SetDescription(t.desc)
	var dp pmetric.NumberDataPoint
	if t.isSum {
		s := m.SetEmptySum()
		s.SetIsMonotonic(t.monotonic)
		s.SetAggregationTemporality(t.temporality)
		dp = s.DataPoints().AppendEmpty()
	} else {
		dp = m.SetEmptyGauge().DataPoints().AppendEmpty()
	}
	t.attrs.CopyTo(dp.Attributes())
	dp.SetDoubleValue(r.Value)
	dp.SetTimestamp(pcommon.Timestamp(uint64(r.TimeNs)))

	v := r.Verdict
	dp.Attributes().PutInt("plausibility.confidence", int64(v.Confidence))
	dp.Attributes().PutInt("plausibility.flags", int64(v.Flags))
	dp.Attributes().PutStr("plausibility.action", actionName(v.Action))
	dp.Attributes().PutInt("plausibility.suppressed", int64(v.Suppressed))
	dp.Attributes().PutInt("plausibility.lag_ms", int64(v.LagMs))
	dp.Attributes().PutStr("plausibility.rung", string(rune('0'+v.Rung)))
	dp.Attributes().PutInt("plausibility.threshold_version", int64(v.ThresholdVersion))
	if r.Count > 1 {
		dp.Attributes().PutInt("plausibility.count", int64(r.Count))
		dp.Attributes().PutDouble("plausibility.sum", r.Sum)
		dp.Attributes().PutDouble("plausibility.min", finiteOr(r.Min))
		dp.Attributes().PutDouble("plausibility.max", finiteOr(r.Max))
	}
}

func finiteOr(v float64) float64 {
	if math.IsInf(v, 0) {
		return 0
	}
	return v
}

func actionName(a uint8) string {
	switch a {
	case core.ActionPass:
		return "pass"
	case core.ActionAnnotate:
		return "annotate"
	case core.ActionDedup:
		return "dedup"
	case core.ActionSummarise:
		return "summarise"
	case core.ActionSample:
		return "sample"
	}
	return "unknown"
}
