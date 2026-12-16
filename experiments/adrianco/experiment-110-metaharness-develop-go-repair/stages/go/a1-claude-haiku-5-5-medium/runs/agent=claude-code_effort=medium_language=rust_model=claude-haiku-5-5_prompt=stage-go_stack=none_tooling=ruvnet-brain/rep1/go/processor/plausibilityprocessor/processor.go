package plausibilityprocessor

import (
	"context"
	"errors"
	"fmt"
	"sync"
	"time"

	"go.opentelemetry.io/collector/consumer"
	"go.opentelemetry.io/collector/pdata/pcommon"
	"go.opentelemetry.io/collector/pdata/pmetric"
	"go.opentelemetry.io/collector/processor"
	"go.opentelemetry.io/collector/processor/processorhelper"

	core "plausibility/core"
)

var errConfigType = errors.New("plausibility: config is not *Config")

// Attribute names (ADR 2). The verdict is carried as data-point attributes.
const (
	AttrKind             = "plausibility.kind"
	AttrConfidence       = "plausibility.confidence"
	AttrFlags            = "plausibility.flags"
	AttrAction           = "plausibility.action"
	AttrSuppressed       = "plausibility.suppressed"
	AttrLagMs            = "plausibility.lag_ms"
	AttrRung             = "plausibility.rung"
	AttrThresholdVersion = "plausibility.threshold_version"
	AttrCount            = "plausibility.count"
	AttrSum              = "plausibility.sum"
	AttrMin              = "plausibility.min"
	AttrMax              = "plausibility.max"
)

// hotProcessor judges numeric data points with the Go hot path. It is safe for concurrent
// use; the filter is guarded by a mutex because it is single-threaded by design.
type hotProcessor struct {
	mu     sync.Mutex
	filter *core.Filter
	next   consumer.Metrics
	// templates holds what is needed to re-create a tracked series' data points. Only
	// series the filter tracks are stored, so this map is bounded by max_series.
	templates map[uint64]*template
	groups    map[string]*group
	// clock gives arrival time in nanoseconds. Tests replace it.
	clock func() int64
	// observe and tick are the filter's entry points. They are fields so that tests can
	// inject a panic and check the fail-open path (R25).
	observe func(core.Sample, core.Emit)
	tick    func(int64, core.Emit)
}

// group is a resource and instrumentation scope, copied once and reused for output.
type group struct {
	holder   pmetric.Metrics
	resource pmetric.ResourceMetrics
	scope    pmetric.ScopeMetrics
}

// template is the identity of a series: where it came from and its datapoint attributes.
type template struct {
	group       *group
	metricName  string
	description string
	unit        string
	attrs       pcommon.Map
}

// batch is the state of one ConsumeMetrics call (or of Shutdown).
type batch struct {
	p       *hotProcessor
	out     pmetric.Metrics
	scopes  map[*group]pmetric.ScopeMetrics
	metrics map[uint64]pmetric.Metric
	// cur is the series being observed; its template is curT (it may not be stored yet).
	cur  uint64
	curT *template
}

func newProcessor(c *Config) (*hotProcessor, error) {
	if err := c.Validate(); err != nil {
		return nil, err
	}
	f := core.NewFilter(c.threshold(), c.MaxSeries)
	return &hotProcessor{
		filter:    f,
		templates: make(map[uint64]*template),
		groups:    make(map[string]*group),
		clock:     func() int64 { return time.Now().UnixNano() },
		observe:   f.Observe,
		tick:      f.Tick,
	}, nil
}

func (p *hotProcessor) start(ctx context.Context, set processor.Settings, c *Config, next consumer.Metrics) (processor.Metrics, error) {
	p.next = next
	return processorhelper.NewMetrics(ctx, set, c, next, p.consume,
		processorhelper.WithShutdown(p.shutdown))
}

// consume judges every numeric gauge and sum data point in md and returns the records
// the filter emitted, as data points with the verdict in their attributes. Other metric
// types are passed through unchanged. Aggregates held by the filter are emitted when
// the filter closes them (a window change, a value change, a missing series or flush).
func (p *hotProcessor) consume(_ context.Context, md pmetric.Metrics) (pmetric.Metrics, error) {
	now := p.clock()
	p.mu.Lock()
	defer p.mu.Unlock()

	b := p.newBatch()
	rms := md.ResourceMetrics()
	for i := 0; i < rms.Len(); i++ {
		rm := rms.At(i)
		for j := 0; j < rm.ScopeMetrics().Len(); j++ {
			sm := rm.ScopeMetrics().At(j)
			g := p.groupFor(rm, sm)
			for k := 0; k < sm.Metrics().Len(); k++ {
				m := sm.Metrics().At(k)
				switch m.Type() {
				case pmetric.MetricTypeGauge:
					b.judge(g, m, m.Gauge().DataPoints(), false, now)
				case pmetric.MetricTypeSum:
					b.judge(g, m, m.Sum().DataPoints(), m.Sum().IsMonotonic(), now)
				default:
					m.CopyTo(b.scope(g).Metrics().AppendEmpty())
				}
			}
		}
	}
	b.cur, b.curT = 0, nil
	p.safeTick(now, b.emit)
	return b.out, nil
}

// safeTick runs the filter's time-driven closes. A panic is recovered so that the
// pipeline keeps running; records already emitted stay valid, and the open aggregates
// are closed by a later tick or by the flush at shutdown.
func (p *hotProcessor) safeTick(now int64, emit core.Emit) {
	defer func() { _ = recover() }()
	p.tick(now, emit)
}

// shutdown flushes pending aggregates to the next consumer.
func (p *hotProcessor) shutdown(ctx context.Context) error {
	p.mu.Lock()
	defer p.mu.Unlock()
	b := p.newBatch()
	p.filter.Flush(b.emit)
	if b.out.DataPointCount() == 0 || p.next == nil {
		return nil
	}
	return p.next.ConsumeMetrics(ctx, b.out)
}

func (p *hotProcessor) newBatch() *batch {
	return &batch{
		p:       p,
		out:     pmetric.NewMetrics(),
		scopes:  make(map[*group]pmetric.ScopeMetrics),
		metrics: make(map[uint64]pmetric.Metric),
	}
}

// judge observes each numeric data point of one metric.
func (b *batch) judge(g *group, m pmetric.Metric, dps pmetric.NumberDataPointSlice, monotonic bool, now int64) {
	p := b.p
	for x := 0; x < dps.Len(); x++ {
		dp := dps.At(x)
		var v float64
		switch dp.ValueType() {
		case pmetric.NumberDataPointValueTypeDouble:
			v = dp.DoubleValue()
		case pmetric.NumberDataPointValueTypeInt:
			v = float64(dp.IntValue())
		default:
			continue
		}
		id := seriesID(fmt.Sprintf("%s\x00%s\x00%v", g.key(), m.Name(), dp.Attributes().AsRaw()))

		t, known := p.templates[id]
		if !known {
			t = &template{
				group:       g,
				metricName:  m.Name(),
				description: m.Description(),
				unit:        m.Unit(),
				attrs:       pcommon.NewMap(),
			}
			dp.Attributes().CopyTo(t.attrs)
		}
		if !known && monotonic && !p.filter.Contains(id) {
			cfg := p.filter.Table().DefaultSeries
			cfg.Kind = core.KindCounter
			p.filter.Register(id, cfg)
		}

		event := dp.Timestamp().AsTime().UnixNano()
		if dp.Timestamp() == 0 {
			event = now
		}
		b.cur, b.curT = id, t
		b.observeOne(core.Sample{Series: id, EventNs: event, ArrivalNs: now, Value: v})
		b.cur, b.curT = 0, nil
		if !known && p.filter.Contains(id) {
			p.templates[id] = t
		}
	}
}

// observeOne feeds one sample to the filter and emits what it produces. The records are
// buffered until the filter returns, so a panic leaves no partial output behind. If the
// filter panics, the sample is forwarded unchanged with the UNCHECKED flag instead of
// crashing the collector pipeline (fail open, R25; the same meaning as ADR 7 uses for
// over-cap samples). The filter may be left inconsistent after a panic; later samples
// still go through it.
func (b *batch) observeOne(s core.Sample) {
	var recs []core.Record
	if !b.observeRecovered(s, &recs) {
		recs = []core.Record{b.uncheckedRecord(s)}
	}
	for i := range recs {
		b.emit(&recs[i])
	}
}

// observeRecovered calls the filter and reports whether it returned normally.
func (b *batch) observeRecovered(s core.Sample, recs *[]core.Record) (ok bool) {
	defer func() {
		if recover() != nil {
			ok = false
		}
	}()
	b.p.observe(s, func(r *core.Record) { *recs = append(*recs, *r) })
	return true
}

// uncheckedRecord is the pass-through record for a sample the filter could not judge.
func (b *batch) uncheckedRecord(s core.Sample) core.Record {
	tbl := b.p.filter.Table()
	fl := core.FlagUnchecked
	return core.Record{
		Kind:     core.RecordSample,
		Series:   s.Series,
		TFirstNs: s.ArrivalNs,
		TLastNs:  s.ArrivalNs,
		EventNs:  s.EventNs,
		Value:    s.Value,
		Count:    1,
		Sum:      s.Value,
		Min:      s.Value,
		Max:      s.Value,
		Verdict: core.Verdict{
			Confidence: core.Confidence(fl, &tbl.Penalties),
			Action:     core.ActionPass,
			Flags:      fl,
			Rung:       core.RungPass,
		},
	}
}

// emit writes one filter record as a data point of the output.
func (b *batch) emit(r *core.Record) {
	t := b.curT
	if r.Series != b.cur || t == nil {
		t = b.p.templates[r.Series]
	}
	if t == nil {
		return
	}
	m, ok := b.metrics[r.Series]
	if !ok {
		m = b.scope(t.group).Metrics().AppendEmpty()
		m.SetName(t.metricName)
		m.SetDescription(t.description)
		m.SetUnit(t.unit)
		m.SetEmptyGauge()
		b.metrics[r.Series] = m
	}
	dp := m.Gauge().DataPoints().AppendEmpty()
	dp.SetTimestamp(pcommon.Timestamp(r.EventNs))
	dp.SetDoubleValue(r.Value)
	t.attrs.CopyTo(dp.Attributes())

	a := dp.Attributes()
	v := r.Verdict
	a.PutStr(AttrKind, r.Kind.String())
	a.PutInt(AttrConfidence, int64(v.Confidence))
	a.PutInt(AttrFlags, int64(v.Flags))
	a.PutStr(AttrAction, v.Action.String())
	a.PutInt(AttrSuppressed, int64(v.Suppressed))
	a.PutInt(AttrLagMs, int64(v.LagMs))
	a.PutStr(AttrRung, v.Rung.String())
	a.PutInt(AttrThresholdVersion, int64(v.ThresholdVersion))
	a.PutInt(AttrCount, int64(r.Count))
	if r.Kind == core.RecordRun || r.Kind == core.RecordSummary {
		a.PutDouble(AttrSum, r.Sum)
		a.PutDouble(AttrMin, r.Min)
		a.PutDouble(AttrMax, r.Max)
	}
}

// scope returns the output ScopeMetrics for a group, creating it on first use.
func (b *batch) scope(g *group) pmetric.ScopeMetrics {
	if sm, ok := b.scopes[g]; ok {
		return sm
	}
	rm := b.out.ResourceMetrics().AppendEmpty()
	g.resource.Resource().CopyTo(rm.Resource())
	rm.SetSchemaUrl(g.resource.SchemaUrl())
	sm := rm.ScopeMetrics().AppendEmpty()
	g.scope.Scope().CopyTo(sm.Scope())
	sm.SetSchemaUrl(g.scope.SchemaUrl())
	b.scopes[g] = sm
	return sm
}

func (g *group) key() string {
	return fmt.Sprintf("%v|%s|%s|%v|%s|%s", g.resource.Resource().Attributes().AsRaw(),
		g.scope.Scope().Name(), g.scope.Scope().Version(), g.scope.Scope().Attributes().AsRaw(),
		g.resource.SchemaUrl(), g.scope.SchemaUrl())
}

// groupFor returns the group for a resource and scope, copying them on first use.
func (p *hotProcessor) groupFor(rm pmetric.ResourceMetrics, sm pmetric.ScopeMetrics) *group {
	holder := pmetric.NewMetrics()
	hr := holder.ResourceMetrics().AppendEmpty()
	rm.Resource().CopyTo(hr.Resource())
	hr.SetSchemaUrl(rm.SchemaUrl())
	hs := hr.ScopeMetrics().AppendEmpty()
	sm.Scope().CopyTo(hs.Scope())
	hs.SetSchemaUrl(sm.SchemaUrl())
	g := &group{holder: holder, resource: hr, scope: hs}
	k := g.key()
	if old, ok := p.groups[k]; ok {
		return old
	}
	p.groups[k] = g
	return g
}

// seriesID is the 64-bit FNV-1a hash of the series name (SPEC.md 3.1).
func seriesID(name string) uint64 {
	h := uint64(0xcbf29ce484222325)
	for i := 0; i < len(name); i++ {
		h ^= uint64(name[i])
		h *= 0x100000001b3
	}
	return h
}
