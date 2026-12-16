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
	"go.uber.org/zap"

	core "plausibility/core"
)

var errBadConfig = errors.New("plausibility: configuration is not *Config")

// Attribute names of the verdict (ADR 2, OTLP form).
const (
	AttrConfidence       = "plausibility.confidence"
	AttrFlags            = "plausibility.flags"
	AttrAction           = "plausibility.action"
	AttrSuppressed       = "plausibility.suppressed"
	AttrLagMs            = "plausibility.lag_ms"
	AttrRung             = "plausibility.rung"
	AttrThresholdVersion = "plausibility.threshold_version"
)

// template is what a series needs to become output data points: its resource, scope,
// metric header and data point attributes. It is built from the first input data point
// of the series, and held only for series the filter tracks (so memory is bounded by
// max_series).
type template struct {
	holder pmetric.Metrics // one resource, one scope, one metric with no data points
	attrs  pcommon.Map     // data point attributes
}

// plausibilityProcessor is the Collector metrics processor. The filter and the output of the call
// in progress are guarded by mu.
type plausibilityProcessor struct {
	cfg    *Config
	next   consumer.Metrics
	logger *zap.Logger
	now    func() time.Time

	mu        sync.Mutex
	filter    *core.Filter
	templates map[uint64]*template
	sinkFn    core.Sink // p.emitRecord, bound once so that observing does not allocate

	// Output of the call in progress.
	out     pmetric.Metrics
	metrics map[uint64]pmetric.Metric

	// The data point being observed. Cleared after each observation: the input it
	// points into is only valid while ConsumeMetrics runs.
	curActive bool
	curID     uint64
	curRM     pmetric.ResourceMetrics
	curSM     pmetric.ScopeMetrics
	curM      pmetric.Metric
	curDP     pmetric.NumberDataPoint
	curTmpl   *template

	stop     chan struct{}
	stopOnce sync.Once
	done     chan struct{}
	started  bool
}

func newProcessor(c *Config, set processor.Settings, next consumer.Metrics) (*plausibilityProcessor, error) {
	if err := c.Validate(); err != nil {
		return nil, err
	}
	p := &plausibilityProcessor{
		cfg:       c,
		next:      next,
		logger:    set.Logger,
		now:       time.Now,
		filter:    core.NewFilter(tableFor(c), c.MaxSeries),
		templates: make(map[uint64]*template),
		stop:      make(chan struct{}),
		done:      make(chan struct{}),
	}
	p.sinkFn = p.emitRecord
	return p, nil
}

// tableFor maps the processor configuration onto the hot-path threshold table.
func tableFor(c *Config) core.Table {
	t := core.DefaultTable()
	t.WindowNs = c.Window.Nanoseconds()
	t.GlobalBudget = c.GlobalBudget
	t.SampleKeep = c.SampleKeep
	t.DefaultSeries.ExpectedIntervalNs = c.ExpectedInterval.Nanoseconds()
	t.DefaultSeries.MaxLagNs = c.MaxLag.Nanoseconds()
	t.DefaultSeries.MaxSkewNs = c.MaxSkew.Nanoseconds()
	return t
}

// Capabilities reports that the processor does not modify its input (it builds new data).
func (p *plausibilityProcessor) Capabilities() consumer.Capabilities {
	return consumer.Capabilities{MutatesData: false}
}

// Start launches the background tick that fires staleness (hazard 1) between batches.
func (p *plausibilityProcessor) Start(_ context.Context, _ component.Host) error {
	p.started = true
	go p.loop()
	return nil
}

func (p *plausibilityProcessor) loop() {
	defer close(p.done)
	t := time.NewTicker(p.cfg.TickInterval)
	defer t.Stop()
	for {
		select {
		case <-p.stop:
			return
		case now := <-t.C:
			p.tick(now)
		}
	}
}

// Shutdown stops the tick and flushes every pending aggregate downstream.
func (p *plausibilityProcessor) Shutdown(ctx context.Context) error {
	p.stopOnce.Do(func() { close(p.stop) })
	if p.started {
		<-p.done
	}
	p.mu.Lock()
	p.beginOutput()
	p.filter.Flush(p.sinkFn)
	out := p.endOutput()
	p.mu.Unlock()
	return p.send(ctx, out)
}

// ConsumeMetrics judges every number data point and forwards the verdicts.
func (p *plausibilityProcessor) ConsumeMetrics(ctx context.Context, md pmetric.Metrics) error {
	arrival := p.now().UnixNano()
	p.mu.Lock()
	p.beginOutput()
	rms := md.ResourceMetrics()
	for i := 0; i < rms.Len(); i++ {
		rm := rms.At(i)
		sms := rm.ScopeMetrics()
		for j := 0; j < sms.Len(); j++ {
			sm := sms.At(j)
			ms := sm.Metrics()
			for k := 0; k < ms.Len(); k++ {
				p.consumeMetric(arrival, rm, sm, ms.At(k))
			}
		}
	}
	p.filter.Tick(arrival, p.sinkFn)
	out := p.endOutput()
	p.mu.Unlock()
	return p.send(ctx, out)
}

func (p *plausibilityProcessor) tick(now time.Time) {
	p.mu.Lock()
	p.beginOutput()
	p.filter.Tick(now.UnixNano(), p.sinkFn)
	out := p.endOutput()
	p.mu.Unlock()
	if err := p.send(context.Background(), out); err != nil {
		p.logger.Error("plausibility: forwarding missing-series verdicts", zap.Error(err))
	}
}

func (p *plausibilityProcessor) beginOutput() {
	p.out = pmetric.NewMetrics()
	p.metrics = make(map[uint64]pmetric.Metric)
}

func (p *plausibilityProcessor) endOutput() pmetric.Metrics {
	out := p.out
	p.out = pmetric.Metrics{}
	p.metrics = nil
	return out
}

func (p *plausibilityProcessor) send(ctx context.Context, out pmetric.Metrics) error {
	if out.MetricCount() == 0 {
		return nil
	}
	return p.next.ConsumeMetrics(ctx, out)
}

func (p *plausibilityProcessor) consumeMetric(arrival int64, rm pmetric.ResourceMetrics, sm pmetric.ScopeMetrics, m pmetric.Metric) {
	switch m.Type() {
	case pmetric.MetricTypeGauge:
		p.consumeDataPoints(arrival, rm, sm, m, m.Gauge().DataPoints(), false)
	case pmetric.MetricTypeSum:
		// A cumulative monotonic sum is a counter (SPEC.md 5, counter rules). Delta sums
		// legitimately fall, so they are judged as gauges.
		counter := m.Sum().IsMonotonic() && m.Sum().AggregationTemporality() == pmetric.AggregationTemporalityCumulative
		p.consumeDataPoints(arrival, rm, sm, m, m.Sum().DataPoints(), counter)
	default:
		// histograms and other types are not judged by the hot path
		p.forwardMetric(rm, sm, m, nil)
	}
}

func (p *plausibilityProcessor) consumeDataPoints(arrival int64, rm pmetric.ResourceMetrics, sm pmetric.ScopeMetrics, m pmetric.Metric, dps pmetric.NumberDataPointSlice, counter bool) {
	// stale markers (no recorded value) carry no sample: forward them unchanged
	stale := func(dp pmetric.NumberDataPoint) bool {
		return dp.Flags().NoRecordedValue() || dp.ValueType() == pmetric.NumberDataPointValueTypeEmpty
	}
	for i := 0; i < dps.Len(); i++ {
		if stale(dps.At(i)) {
			p.forwardMetric(rm, sm, m, stale)
			break
		}
	}
	for i := 0; i < dps.Len(); i++ {
		if dp := dps.At(i); !stale(dp) {
			p.observeDataPoint(arrival, rm, sm, m, dp, counter)
		}
	}
}

// observeDataPoint runs one data point through the hot path.
func (p *plausibilityProcessor) observeDataPoint(arrival int64, rm pmetric.ResourceMetrics, sm pmetric.ScopeMetrics, m pmetric.Metric, dp pmetric.NumberDataPoint, counter bool) {
	id := core.SeriesID(seriesKey(rm, m, dp))
	if !p.filter.Tracked(id) {
		p.filter.Register(id, p.seriesConfig(counter))
	}
	event := int64(dp.Timestamp())
	if event == 0 {
		event = arrival
	}
	value := dp.DoubleValue()
	if dp.ValueType() == pmetric.NumberDataPointValueTypeInt {
		value = float64(dp.IntValue())
	}

	p.curActive, p.curID = true, id
	p.curRM, p.curSM, p.curM, p.curDP = rm, sm, m, dp
	p.curTmpl = nil
	p.filter.Observe(&core.Sample{Series: id, EventNs: event, ArrivalNs: arrival, Value: value}, p.sinkFn)
	if _, ok := p.templates[id]; !ok && p.filter.Tracked(id) {
		p.templates[id] = p.templateFor(id)
	}
	p.curActive = false
	p.curRM, p.curSM, p.curM, p.curDP = pmetric.ResourceMetrics{}, pmetric.ScopeMetrics{}, pmetric.Metric{}, pmetric.NumberDataPoint{}
	p.curTmpl = nil
}

func (p *plausibilityProcessor) seriesConfig(counter bool) core.SeriesConfig {
	c := core.DefaultSeriesConfig()
	c.ExpectedIntervalNs = p.cfg.ExpectedInterval.Nanoseconds()
	c.MaxLagNs = p.cfg.MaxLag.Nanoseconds()
	c.MaxSkewNs = p.cfg.MaxSkew.Nanoseconds()
	if counter {
		c.Kind = core.KindCounter
	}
	return c
}

// templateFor returns the template of a series: the one being observed, or a stored
// one for a series seen before.
func (p *plausibilityProcessor) templateFor(id uint64) *template {
	if p.curActive && id == p.curID {
		if p.curTmpl == nil {
			p.curTmpl = buildTemplate(p.curRM, p.curSM, p.curM, p.curDP)
		}
		return p.curTmpl
	}
	return p.templates[id]
}

func buildTemplate(rm pmetric.ResourceMetrics, sm pmetric.ScopeMetrics, m pmetric.Metric, dp pmetric.NumberDataPoint) *template {
	holder := pmetric.NewMetrics()
	hrm := holder.ResourceMetrics().AppendEmpty()
	rm.Resource().CopyTo(hrm.Resource())
	hrm.SetSchemaUrl(rm.SchemaUrl())
	hsm := hrm.ScopeMetrics().AppendEmpty()
	sm.Scope().CopyTo(hsm.Scope())
	hsm.SetSchemaUrl(sm.SchemaUrl())
	hm := hsm.Metrics().AppendEmpty()
	hm.SetName(m.Name())
	hm.SetDescription(m.Description())
	hm.SetUnit(m.Unit())
	if m.Type() == pmetric.MetricTypeSum {
		s := hm.SetEmptySum()
		s.SetIsMonotonic(m.Sum().IsMonotonic())
		s.SetAggregationTemporality(m.Sum().AggregationTemporality())
	} else {
		hm.SetEmptyGauge()
	}
	attrs := pcommon.NewMap()
	dp.Attributes().CopyTo(attrs)
	return &template{holder: holder, attrs: attrs}
}

// emitRecord turns one hot-path record into a data point of the output.
func (p *plausibilityProcessor) emitRecord(r *core.Record) {
	t := p.templateFor(r.Series)
	if t == nil {
		// Cannot happen: every tracked series has a template once observed.
		p.logger.Error("plausibility: record for a series without a template", zap.Uint64("series", r.Series))
		return
	}
	m, ok := p.metrics[r.Series]
	if !ok {
		rm := p.out.ResourceMetrics().AppendEmpty()
		t.holder.ResourceMetrics().At(0).CopyTo(rm)
		m = rm.ScopeMetrics().At(0).Metrics().At(0)
		p.metrics[r.Series] = m
	}
	var dp pmetric.NumberDataPoint
	if m.Type() == pmetric.MetricTypeSum {
		dp = m.Sum().DataPoints().AppendEmpty()
	} else {
		dp = m.Gauge().DataPoints().AppendEmpty()
	}
	dp.SetTimestamp(pcommon.Timestamp(uint64(r.EventNs)))
	if r.Kind != core.KindMissing {
		dp.SetDoubleValue(r.Value)
	}
	t.attrs.CopyTo(dp.Attributes())
	setVerdictAttributes(dp.Attributes(), &r.Verdict)
}

func setVerdictAttributes(a pcommon.Map, v *core.Verdict) {
	a.PutInt(AttrConfidence, int64(v.Confidence))
	a.PutInt(AttrFlags, int64(v.Flags))
	a.PutStr(AttrAction, v.Action.String())
	a.PutInt(AttrSuppressed, int64(v.Suppressed))
	a.PutInt(AttrLagMs, int64(v.LagMs))
	a.PutStr(AttrRung, v.Rung.String())
	a.PutInt(AttrThresholdVersion, int64(v.ThresholdVersion))
}

// forwardMetric appends a copy of m to the output, keeping only the data points that
// keep accepts (all of them if keep is nil).
func (p *plausibilityProcessor) forwardMetric(rm pmetric.ResourceMetrics, sm pmetric.ScopeMetrics, m pmetric.Metric, keep func(pmetric.NumberDataPoint) bool) {
	orm := p.out.ResourceMetrics().AppendEmpty()
	rm.Resource().CopyTo(orm.Resource())
	orm.SetSchemaUrl(rm.SchemaUrl())
	osm := orm.ScopeMetrics().AppendEmpty()
	sm.Scope().CopyTo(osm.Scope())
	osm.SetSchemaUrl(sm.SchemaUrl())
	om := osm.Metrics().AppendEmpty()
	m.CopyTo(om)
	if keep == nil {
		return
	}
	var dps pmetric.NumberDataPointSlice
	switch om.Type() {
	case pmetric.MetricTypeGauge:
		dps = om.Gauge().DataPoints()
	case pmetric.MetricTypeSum:
		dps = om.Sum().DataPoints()
	default:
		return
	}
	dps.RemoveIf(func(dp pmetric.NumberDataPoint) bool { return !keep(dp) })
}

// seriesKey identifies a series: metric name, then resource and data point attributes
// in sorted order. Its FNV-1a hash is the series id (SPEC.md 3.1).
func seriesKey(rm pmetric.ResourceMetrics, m pmetric.Metric, dp pmetric.NumberDataPoint) string {
	var b strings.Builder
	b.WriteString(m.Name())
	b.WriteByte(0)
	writeAttrs(&b, rm.Resource().Attributes())
	writeAttrs(&b, dp.Attributes())
	return b.String()
}

func writeAttrs(b *strings.Builder, a pcommon.Map) {
	pairs := make([]string, 0, a.Len())
	a.Range(func(k string, v pcommon.Value) bool {
		pairs = append(pairs, k+"="+v.AsString())
		return true
	})
	sort.Strings(pairs)
	for _, p := range pairs {
		b.WriteString(p)
		b.WriteByte(0)
	}
	b.WriteByte(1)
}

var _ processor.Metrics = (*plausibilityProcessor)(nil)
