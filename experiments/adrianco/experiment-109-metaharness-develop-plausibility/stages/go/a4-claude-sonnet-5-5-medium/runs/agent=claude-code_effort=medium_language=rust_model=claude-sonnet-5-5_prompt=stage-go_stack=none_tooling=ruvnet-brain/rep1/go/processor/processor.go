package plausibility

import (
	"context"
	"slices"
	"sync"
	"time"

	"go.opentelemetry.io/collector/component"
	"go.opentelemetry.io/collector/consumer"
	"go.opentelemetry.io/collector/pdata/pcommon"
	"go.opentelemetry.io/collector/pdata/pmetric"

	"github.com/plausibility/plausibility/go/core"
)

// Attribute names carrying the verdict on every emitted data point (SPEC.md 2).
const (
	AttrConfidence       = "plausibility.confidence"
	AttrAction           = "plausibility.action"
	AttrRung             = "plausibility.rung"
	AttrFlags            = "plausibility.flags"
	AttrHazards          = "plausibility.hazards"
	AttrSuppressed       = "plausibility.suppressed"
	AttrLagMs            = "plausibility.lag_ms"
	AttrThresholdVersion = "plausibility.threshold_version"
	AttrFormatVersion    = "plausibility.format_version"
	AttrVerdict          = "plausibility.verdict" // the raw 16-byte wire record
	AttrRecord           = "plausibility.record"  // sample | run | summary | missing
	AttrCount            = "plausibility.count"
	AttrSum              = "plausibility.sum"
	AttrMin              = "plausibility.min"
	AttrMax              = "plausibility.max"
)

type template struct {
	resource  pcommon.Resource
	schemaURL string
	scope     pcommon.InstrumentationScope
	name      string
	desc      string
	unit      string
	isSum     bool
	monotonic bool
	temporal  pmetric.AggregationTemporality
	attrs     pcommon.Map
	start     pcommon.Timestamp
}

type processorImpl struct {
	cfg   *Config
	next  consumer.Metrics
	now   func() time.Time
	rules map[string]*SeriesRule

	mu    sync.Mutex
	f     *core.Filter
	tmpl  map[uint64]*template
	recs  []core.Record
	sink  core.Sink
	stop  chan struct{}
	wg    sync.WaitGroup
	pairs []string
}

var _ component.Component = (*processorImpl)(nil)

func newProcessor(cfg *Config, next consumer.Metrics, now func() time.Time) (*processorImpl, error) {
	if err := cfg.Validate(); err != nil {
		return nil, err
	}
	if now == nil {
		now = time.Now
	}
	t := core.DefaultTable()
	if cfg.Window > 0 {
		t.WindowNs = cfg.Window.Nanoseconds()
	}
	if cfg.GlobalBudget > 0 {
		t.GlobalBudget = cfg.GlobalBudget
	}
	if cfg.SampleKeep != nil {
		t.SampleKeep = *cfg.SampleKeep
	}
	if cfg.MissingFactor > 0 {
		t.MissingFactor = cfg.MissingFactor
	}
	if cfg.InfrequentFactor > 0 {
		t.InfrequentFactor = cfg.InfrequentFactor
	}
	if cfg.ThresholdVersion > 0 {
		t.Version = cfg.ThresholdVersion
	}
	if cfg.ColdMode == "required" {
		t.ColdMode = core.ColdRequired
	}
	p := &processorImpl{
		cfg: cfg, next: next, now: now,
		rules: map[string]*SeriesRule{},
		f:     core.NewFilter(t, cfg.MaxSeries),
		tmpl:  map[uint64]*template{},
	}
	for i := range cfg.Series {
		p.rules[cfg.Series[i].Metric] = &cfg.Series[i]
	}
	p.sink = func(r *core.Record) { p.recs = append(p.recs, *r) }
	return p, nil
}

// Capabilities: the processor rewrites the data it is given.
func (p *processorImpl) Capabilities() consumer.Capabilities {
	return consumer.Capabilities{MutatesData: true}
}

// Start launches the tick timer that detects missing series when no data arrives.
func (p *processorImpl) Start(context.Context, component.Host) error {
	if p.cfg.TickInterval <= 0 {
		return nil
	}
	p.stop = make(chan struct{})
	p.wg.Add(1)
	go func() {
		defer p.wg.Done()
		tk := time.NewTicker(p.cfg.TickInterval)
		defer tk.Stop()
		for {
			select {
			case <-p.stop:
				return
			case <-tk.C:
				p.emitTick(context.Background())
			}
		}
	}()
	return nil
}

// Shutdown stops the timer and flushes pending aggregates downstream.
func (p *processorImpl) Shutdown(ctx context.Context) error {
	if p.stop != nil {
		close(p.stop)
		p.wg.Wait()
		p.stop = nil
	}
	p.mu.Lock()
	p.recs = p.recs[:0]
	p.f.Flush(p.sink)
	md := p.build(p.recs)
	p.mu.Unlock()
	if md.DataPointCount() > 0 {
		return p.next.ConsumeMetrics(ctx, md)
	}
	return nil
}

func (p *processorImpl) emitTick(ctx context.Context) {
	p.mu.Lock()
	p.recs = p.recs[:0]
	p.f.Tick(p.now().UnixNano(), p.sink)
	md := p.build(p.recs)
	p.mu.Unlock()
	if md.DataPointCount() > 0 {
		_ = p.next.ConsumeMetrics(ctx, md)
	}
}

// ConsumeMetrics judges every gauge and sum data point and forwards the batch with
// verdict attributes. Aggregated samples (dedup, summarise, sample) are replaced by the
// records the hot path emits for them; other metric types pass through unchecked.
func (p *processorImpl) ConsumeMetrics(ctx context.Context, md pmetric.Metrics) error {
	p.mu.Lock()
	now := p.now().UnixNano()
	rms := md.ResourceMetrics()
	for i := 0; i < rms.Len(); i++ {
		rm := rms.At(i)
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
					dps = m.Sum().DataPoints()
					isSum = true
				default:
					continue
				}
				p.processPoints(rm, sm, m, dps, isSum, now)
			}
		}
	}
	// advance stream time: missing series, and aggregates closed by it, ride along
	p.recs = p.recs[:0]
	p.f.Tick(now, p.sink)
	extra := p.build(p.recs)
	p.mu.Unlock()
	extra.ResourceMetrics().MoveAndAppendTo(md.ResourceMetrics())
	return p.next.ConsumeMetrics(ctx, md)
}

func (p *processorImpl) processPoints(rm pmetric.ResourceMetrics, sm pmetric.ScopeMetrics, m pmetric.Metric,
	dps pmetric.NumberDataPointSlice, isSum bool, now int64) {
	out := pmetric.NewNumberDataPointSlice()
	for i := 0; i < dps.Len(); i++ {
		dp := dps.At(i)
		if dp.Flags().NoRecordedValue() {
			dp.CopyTo(out.AppendEmpty())
			continue
		}
		id := p.seriesID(rm.Resource(), m.Name(), dp.Attributes())
		if !p.f.Contains(id) {
			p.register(id, m, isSum)
		}
		var v float64
		if dp.ValueType() == pmetric.NumberDataPointValueTypeInt {
			v = float64(dp.IntValue())
		} else {
			v = dp.DoubleValue()
		}
		ev := int64(dp.Timestamp())
		if ev == 0 {
			ev = now
		}
		s := core.Sample{Series: id, EventNs: ev, ArrivalNs: now, Value: v}
		p.recs = p.recs[:0]
		p.f.Observe(&s, p.sink)
		if _, ok := p.tmpl[id]; !ok && p.f.Contains(id) {
			p.remember(id, rm, sm, m, isSum, dp)
		}
		for r := range p.recs {
			o := out.AppendEmpty()
			dp.CopyTo(o)
			rec := &p.recs[r]
			if rec.Kind != core.KindSample {
				o.SetDoubleValue(rec.Value)
				o.SetTimestamp(pcommon.Timestamp(rec.EventNs))
			}
			setVerdict(o.Attributes(), rec)
		}
	}
	dps.RemoveIf(func(pmetric.NumberDataPoint) bool { return true })
	out.MoveAndAppendTo(dps)
}

func (p *processorImpl) register(id uint64, m pmetric.Metric, isSum bool) {
	cfg := core.DefaultSeriesConfig()
	if isSum && m.Sum().IsMonotonic() {
		cfg.Kind = core.KindCounter
	}
	if r, ok := p.rules[m.Name()]; ok {
		if k, ok := core.KindFromName(r.Kind); ok {
			cfg.Kind = k
		}
		if r.ExpectedInterval > 0 {
			cfg.ExpectedIntervalNs = r.ExpectedInterval.Nanoseconds()
		}
		if r.Min != nil {
			cfg.Min = *r.Min
		}
		if r.Max != nil {
			cfg.Max = *r.Max
		}
		if r.MaxStep != nil {
			cfg.MaxStep = *r.MaxStep
		}
		if r.MaxLag != nil {
			cfg.MaxLagNs = r.MaxLag.Nanoseconds()
		}
		if r.MaxSkew != nil {
			cfg.MaxSkewNs = r.MaxSkew.Nanoseconds()
		}
		cfg.Budget = r.Budget
	}
	p.f.Register(id, cfg)
}

func (p *processorImpl) remember(id uint64, rm pmetric.ResourceMetrics, sm pmetric.ScopeMetrics,
	m pmetric.Metric, isSum bool, dp pmetric.NumberDataPoint) {
	t := &template{
		resource: pcommon.NewResource(), schemaURL: rm.SchemaUrl(), scope: pcommon.NewInstrumentationScope(),
		name: m.Name(), desc: m.Description(), unit: m.Unit(), isSum: isSum,
		attrs: pcommon.NewMap(), start: dp.StartTimestamp(),
	}
	rm.Resource().CopyTo(t.resource)
	sm.Scope().CopyTo(t.scope)
	dp.Attributes().CopyTo(t.attrs)
	if isSum {
		t.monotonic = m.Sum().IsMonotonic()
		t.temporal = m.Sum().AggregationTemporality()
	}
	p.tmpl[id] = t
}

// build turns records of the timer/flush path into a Metrics batch using stored templates.
func (p *processorImpl) build(recs []core.Record) pmetric.Metrics {
	md := pmetric.NewMetrics()
	for i := range recs {
		rec := &recs[i]
		t, ok := p.tmpl[rec.Series]
		if !ok {
			continue
		}
		rm := md.ResourceMetrics().AppendEmpty()
		t.resource.CopyTo(rm.Resource())
		rm.SetSchemaUrl(t.schemaURL)
		sm := rm.ScopeMetrics().AppendEmpty()
		t.scope.CopyTo(sm.Scope())
		m := sm.Metrics().AppendEmpty()
		m.SetName(t.name)
		m.SetDescription(t.desc)
		m.SetUnit(t.unit)
		var dp pmetric.NumberDataPoint
		if t.isSum {
			s := m.SetEmptySum()
			s.SetIsMonotonic(t.monotonic)
			s.SetAggregationTemporality(t.temporal)
			dp = s.DataPoints().AppendEmpty()
		} else {
			dp = m.SetEmptyGauge().DataPoints().AppendEmpty()
		}
		t.attrs.CopyTo(dp.Attributes())
		dp.SetStartTimestamp(t.start)
		dp.SetDoubleValue(rec.Value)
		if rec.Kind == core.KindMissing {
			dp.SetTimestamp(pcommon.Timestamp(rec.TLastNs))
			dp.SetFlags(dp.Flags().WithNoRecordedValue(true)) // OTLP staleness marker
		} else {
			dp.SetTimestamp(pcommon.Timestamp(rec.EventNs))
		}
		setVerdict(dp.Attributes(), rec)
	}
	return md
}

// setVerdict writes the verdict (and, for aggregates, their statistics) as attributes.
func setVerdict(a pcommon.Map, r *core.Record) {
	v := r.Verdict
	a.PutInt(AttrConfidence, int64(v.Confidence))
	a.PutStr(AttrAction, v.Action.String())
	a.PutStr(AttrRung, v.Rung.String())
	a.PutInt(AttrFlags, int64(v.Flags))
	hz := a.PutEmptySlice(AttrHazards)
	for b := 0; b < len(core.FlagNames); b++ {
		if v.Flags&(1<<uint(b)) != 0 {
			hz.AppendEmpty().SetStr(core.FlagNames[b])
		}
	}
	a.PutInt(AttrSuppressed, int64(v.Suppressed))
	a.PutInt(AttrLagMs, int64(v.LagMs))
	a.PutInt(AttrThresholdVersion, int64(v.ThresholdVersion))
	a.PutInt(AttrFormatVersion, int64(v.FormatVersion))
	wire := v.Bytes()
	a.PutEmptyBytes(AttrVerdict).FromRaw(wire[:])
	a.PutStr(AttrRecord, r.Kind.String())
	if r.Kind == core.KindRun || r.Kind == core.KindSummary {
		a.PutInt(AttrCount, int64(r.Count))
		a.PutDouble(AttrSum, r.Sum)
		a.PutDouble(AttrMin, r.Min)
		a.PutDouble(AttrMax, r.Max)
	}
}

// seriesID is the FNV-1a (SPEC.md 3.1) of the canonical series name: metric name, then
// resource and data-point attributes sorted by key.
func (p *processorImpl) seriesID(res pcommon.Resource, name string, attrs pcommon.Map) uint64 {
	p.pairs = p.pairs[:0]
	collect := func(prefix string, m pcommon.Map) {
		m.Range(func(k string, v pcommon.Value) bool {
			p.pairs = append(p.pairs, prefix+k+"="+v.AsString())
			return true
		})
	}
	collect("r:", res.Attributes())
	collect("a:", attrs)
	slices.Sort(p.pairs)
	h := core.FNV1a(name)
	for _, s := range p.pairs {
		h = core.FNV1aAppend(h, "\x00"+s)
	}
	return h
}
