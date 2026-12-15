// Package processor is the `plausibility` OpenTelemetry Collector processor
// (ADR 3). It runs the native Go hot path (go/core) over OTLP metric data
// points and log records and attaches the verdict as attributes (ADR 2).
//
// Records that stand for several samples (runs, summaries, sampled groups)
// are emitted as one data point carrying the summary values
// (`plausibility.count`, `.sum`, `.min`, `.max`) and the same verdict
// attributes. Missing-update records found by the staleness timer are
// emitted as data points with a NaN value and the MISSING flag.
package processor

import (
	"context"
	"fmt"
	"hash/fnv"
	"regexp"
	"sort"
	"sync"
	"time"

	"go.opentelemetry.io/collector/component"
	"go.opentelemetry.io/collector/consumer"
	"go.opentelemetry.io/collector/pdata/pcommon"
	"go.opentelemetry.io/collector/pdata/plog"
	"go.opentelemetry.io/collector/pdata/pmetric"
	"go.opentelemetry.io/collector/processor"
	"go.opentelemetry.io/collector/processor/processorhelper"

	"github.com/plausibility/plausibility/go/core"
)

const typeStr = "plausibility"

// Config is the processor configuration.
type Config struct {
	MaxSeries    int           `mapstructure:"max_series"`
	Window       time.Duration `mapstructure:"window"`
	Budget       uint32        `mapstructure:"budget"`
	GlobalBudget uint32        `mapstructure:"global_budget"`
	SampleKeep   uint32        `mapstructure:"sample_keep"`
	TickInterval time.Duration `mapstructure:"tick_interval"`
	ColdEnabled  bool          `mapstructure:"cold_enabled"`
}

func (c *Config) Validate() error {
	if c.MaxSeries < 1 || c.Window <= 0 || c.Budget < 1 || c.SampleKeep < 1 {
		return fmt.Errorf("plausibility: max_series, window, budget and sample_keep must be positive")
	}
	return nil
}

func (c *Config) coreConfig() core.Config {
	cc := core.DefaultConfig()
	cc.MaxSeries = c.MaxSeries
	cc.WindowNs = c.Window.Nanoseconds()
	cc.Budget = c.Budget
	cc.GlobalBudget = c.GlobalBudget
	cc.SampleKeep = c.SampleKeep
	cc.ColdEnabled = c.ColdEnabled
	return cc
}

func createDefaultConfig() component.Config {
	d := core.DefaultConfig()
	return &Config{MaxSeries: d.MaxSeries, Window: time.Second, Budget: d.Budget, GlobalBudget: d.GlobalBudget,
		SampleKeep: d.SampleKeep, TickInterval: 100 * time.Millisecond}
}

// NewFactory returns the processor factory for the Collector builder (ocb).
func NewFactory() processor.Factory {
	return processor.NewFactory(component.MustNewType(typeStr), createDefaultConfig,
		processor.WithMetrics(createMetrics, component.StabilityLevelAlpha),
		processor.WithLogs(createLogs, component.StabilityLevelAlpha))
}

func createMetrics(ctx context.Context, set processor.Settings, cfg component.Config, next consumer.Metrics) (processor.Metrics, error) {
	p := New(cfg.(*Config), nil)
	p.nextMetrics = next
	return processorhelper.NewMetrics(ctx, set, cfg, next, p.ProcessMetrics,
		processorhelper.WithStart(p.Start), processorhelper.WithShutdown(p.Shutdown),
		processorhelper.WithCapabilities(consumer.Capabilities{MutatesData: true}))
}

func createLogs(ctx context.Context, set processor.Settings, cfg component.Config, next consumer.Logs) (processor.Logs, error) {
	p := New(cfg.(*Config), nil)
	return processorhelper.NewLogs(ctx, set, cfg, next, p.ProcessLogs,
		processorhelper.WithCapabilities(consumer.Capabilities{MutatesData: true}))
}

// metricTemplate remembers where a series lives so records can be rebuilt.
type metricTemplate struct {
	resource  pcommon.Resource
	scope     pcommon.InstrumentationScope
	name      string
	unit      string
	isSum     bool
	monotonic bool
	attrs     pcommon.Map
}

type logTemplate struct {
	resource pcommon.Resource
	scope    pcommon.InstrumentationScope
	last     plog.LogRecord
}

// Processor holds one hot-path filter shared by all batches.
type Processor struct {
	cfg         *Config
	mu          sync.Mutex
	filter      *core.Filter
	now         func() time.Time
	metrics     map[uint64]*metricTemplate
	logs        map[uint64]*logTemplate
	seq         uint64
	nextMetrics consumer.Metrics
	stop        chan struct{}
	wg          sync.WaitGroup
	Panics      uint64
}

// New builds a processor. `now` may be nil (wall clock).
func New(cfg *Config, now func() time.Time) *Processor {
	if now == nil {
		now = time.Now
	}
	return &Processor{cfg: cfg, filter: core.New(cfg.coreConfig()), now: now,
		metrics: map[uint64]*metricTemplate{}, logs: map[uint64]*logTemplate{}}
}

// Start launches the staleness timer that emits missing-update records.
func (p *Processor) Start(context.Context, component.Host) error {
	if p.cfg.TickInterval <= 0 || p.nextMetrics == nil {
		return nil
	}
	p.stop = make(chan struct{})
	p.wg.Add(1)
	go func() {
		defer p.wg.Done()
		t := time.NewTicker(p.cfg.TickInterval)
		defer t.Stop()
		for {
			select {
			case <-p.stop:
				return
			case <-t.C:
				if md := p.Tick(); md.DataPointCount() > 0 {
					_ = p.nextMetrics.ConsumeMetrics(context.Background(), md)
				}
			}
		}
	}()
	return nil
}

func (p *Processor) Shutdown(context.Context) error {
	if p.stop != nil {
		close(p.stop)
		p.wg.Wait()
		p.stop = nil
	}
	return nil
}

func seriesID(parts ...pcommon.Map) func(name string) uint64 {
	return func(name string) uint64 {
		h := fnv.New64a()
		h.Write([]byte(name))
		for _, m := range parts {
			keys := make([]string, 0, m.Len())
			m.Range(func(k string, _ pcommon.Value) bool { keys = append(keys, k); return true })
			sort.Strings(keys)
			for _, k := range keys {
				v, _ := m.Get(k)
				h.Write([]byte{0})
				h.Write([]byte(k))
				h.Write([]byte{1})
				h.Write([]byte(v.AsString()))
			}
		}
		return h.Sum64()
	}
}

// SetVerdict writes the verdict attributes of ADR 2 onto a map.
func SetVerdict(m pcommon.Map, r *core.Record) {
	v := r.Verdict
	m.PutInt("plausibility.confidence", int64(v.Confidence))
	m.PutInt("plausibility.flags", int64(v.Flags))
	m.PutStr("plausibility.action", v.Action.String())
	m.PutInt("plausibility.suppressed", int64(v.Suppressed))
	m.PutInt("plausibility.lag_ms", int64(v.LagMs))
	m.PutStr("plausibility.rung", core.RungNames[v.Rung])
	m.PutInt("plausibility.threshold_version", int64(v.ThresholdVersion))
	if r.Kind != core.KindSample || r.Count > 1 {
		m.PutStr("plausibility.kind", core.RecordKindNames[r.Kind])
		m.PutInt("plausibility.count", int64(r.Count))
		m.PutDouble("plausibility.sum", r.Sum)
		m.PutDouble("plausibility.min", r.Min)
		m.PutDouble("plausibility.max", r.Max)
	}
}

// metricBuilder assembles output metrics grouped by template.
type metricBuilder struct {
	out   pmetric.Metrics
	slots map[*metricTemplate]pmetric.Metric
}

func newMetricBuilder() *metricBuilder {
	return &metricBuilder{out: pmetric.NewMetrics(), slots: map[*metricTemplate]pmetric.Metric{}}
}

func (b *metricBuilder) add(t *metricTemplate, r *core.Record) {
	m, ok := b.slots[t]
	if !ok {
		rm := b.out.ResourceMetrics().AppendEmpty()
		t.resource.CopyTo(rm.Resource())
		sm := rm.ScopeMetrics().AppendEmpty()
		t.scope.CopyTo(sm.Scope())
		m = sm.Metrics().AppendEmpty()
		m.SetName(t.name)
		m.SetUnit(t.unit)
		if t.isSum {
			s := m.SetEmptySum()
			s.SetIsMonotonic(t.monotonic)
			s.SetAggregationTemporality(pmetric.AggregationTemporalityCumulative)
		} else {
			m.SetEmptyGauge()
		}
		b.slots[t] = m
	}
	var dp pmetric.NumberDataPoint
	if t.isSum {
		dp = m.Sum().DataPoints().AppendEmpty()
	} else {
		dp = m.Gauge().DataPoints().AppendEmpty()
	}
	t.attrs.CopyTo(dp.Attributes())
	dp.SetDoubleValue(r.Value)
	dp.SetTimestamp(pcommon.Timestamp(r.LastNs))
	if r.FirstNs != r.LastNs {
		dp.SetStartTimestamp(pcommon.Timestamp(r.FirstNs))
	}
	SetVerdict(dp.Attributes(), r)
}

// ProcessMetrics judges every number data point. Histograms and summaries
// pass through untouched with the UNCHECKED flag.
func (p *Processor) ProcessMetrics(_ context.Context, md pmetric.Metrics) (out pmetric.Metrics, err error) {
	p.mu.Lock()
	defer p.mu.Unlock()
	defer func() {
		if rec := recover(); rec != nil { // fail open (ADR 7)
			p.Panics++
			p.filter = core.New(p.cfg.coreConfig())
			markUnchecked(md)
			out, err = md, nil
		}
	}()
	b := newMetricBuilder()
	arrival := p.now().UnixNano()
	emit := func(r *core.Record) {
		if t, ok := p.metrics[r.Series]; ok {
			b.add(t, r)
		}
	}
	p.filter.Tick(arrival, emit)
	rms := md.ResourceMetrics()
	for i := 0; i < rms.Len(); i++ {
		rm := rms.At(i)
		for j := 0; j < rm.ScopeMetrics().Len(); j++ {
			sm := rm.ScopeMetrics().At(j)
			for k := 0; k < sm.Metrics().Len(); k++ {
				m := sm.Metrics().At(k)
				var dps pmetric.NumberDataPointSlice
				isSum, mono := false, false
				switch m.Type() {
				case pmetric.MetricTypeGauge:
					dps = m.Gauge().DataPoints()
				case pmetric.MetricTypeSum:
					dps, isSum, mono = m.Sum().DataPoints(), true, m.Sum().IsMonotonic()
				default:
					passUnchecked(b, rm, sm, m)
					continue
				}
				for d := 0; d < dps.Len(); d++ {
					dp := dps.At(d)
					id := seriesID(rm.Resource().Attributes(), dp.Attributes())(m.Name())
					t, ok := p.metrics[id]
					if !ok {
						t = &metricTemplate{resource: pcommon.NewResource(), scope: pcommon.NewInstrumentationScope(),
							name: m.Name(), unit: m.Unit(), isSum: isSum, monotonic: mono, attrs: pcommon.NewMap()}
						rm.Resource().CopyTo(t.resource)
						sm.Scope().CopyTo(t.scope)
						dp.Attributes().CopyTo(t.attrs)
						if len(p.metrics) < 4*p.cfg.MaxSeries {
							p.metrics[id] = t
						}
					}
					v := dp.DoubleValue()
					if dp.ValueType() == pmetric.NumberDataPointValueTypeInt {
						v = float64(dp.IntValue())
					}
					kind := core.Gauge
					if isSum && mono {
						kind = core.Counter
					}
					p.seq++
					s := core.Sample{Series: id, Seq: 0, EventNs: int64(dp.Timestamp()), ArrivalNs: arrival, Value: v, Kind: kind}
					p.filter.Observe(&s, func(r *core.Record) {
						if tt, ok := p.metrics[r.Series]; ok {
							b.add(tt, r)
						} else {
							b.add(t, r) // over the template cap: still emitted
						}
					})
				}
			}
		}
	}
	return b.out, nil
}

func passUnchecked(b *metricBuilder, rm pmetric.ResourceMetrics, sm pmetric.ScopeMetrics, m pmetric.Metric) {
	orm := b.out.ResourceMetrics().AppendEmpty()
	rm.Resource().CopyTo(orm.Resource())
	osm := orm.ScopeMetrics().AppendEmpty()
	sm.Scope().CopyTo(osm.Scope())
	om := osm.Metrics().AppendEmpty()
	m.CopyTo(om)
	forEachAttrs(om, func(a pcommon.Map) { a.PutInt("plausibility.flags", int64(core.Unchecked)) })
}

func forEachAttrs(m pmetric.Metric, f func(pcommon.Map)) {
	switch m.Type() {
	case pmetric.MetricTypeGauge:
		for i := 0; i < m.Gauge().DataPoints().Len(); i++ {
			f(m.Gauge().DataPoints().At(i).Attributes())
		}
	case pmetric.MetricTypeSum:
		for i := 0; i < m.Sum().DataPoints().Len(); i++ {
			f(m.Sum().DataPoints().At(i).Attributes())
		}
	case pmetric.MetricTypeHistogram:
		for i := 0; i < m.Histogram().DataPoints().Len(); i++ {
			f(m.Histogram().DataPoints().At(i).Attributes())
		}
	case pmetric.MetricTypeExponentialHistogram:
		for i := 0; i < m.ExponentialHistogram().DataPoints().Len(); i++ {
			f(m.ExponentialHistogram().DataPoints().At(i).Attributes())
		}
	case pmetric.MetricTypeSummary:
		for i := 0; i < m.Summary().DataPoints().Len(); i++ {
			f(m.Summary().DataPoints().At(i).Attributes())
		}
	}
}

func markUnchecked(md pmetric.Metrics) {
	rms := md.ResourceMetrics()
	for i := 0; i < rms.Len(); i++ {
		for j := 0; j < rms.At(i).ScopeMetrics().Len(); j++ {
			ms := rms.At(i).ScopeMetrics().At(j).Metrics()
			for k := 0; k < ms.Len(); k++ {
				forEachAttrs(ms.At(k), func(a pcommon.Map) {
					a.PutInt("plausibility.flags", int64(core.Unchecked))
					a.PutInt("plausibility.confidence", int64(core.Confidence(core.Unchecked)))
				})
			}
		}
	}
}

// Tick runs the staleness timer at the current time and returns any
// missing-update and closed-window records as metrics.
func (p *Processor) Tick() pmetric.Metrics {
	p.mu.Lock()
	defer p.mu.Unlock()
	b := newMetricBuilder()
	p.filter.Tick(p.now().UnixNano(), func(r *core.Record) {
		if t, ok := p.metrics[r.Series]; ok {
			b.add(t, r)
		}
	})
	return b.out
}

// Flush closes every open aggregate.
func (p *Processor) Flush() pmetric.Metrics {
	p.mu.Lock()
	defer p.mu.Unlock()
	b := newMetricBuilder()
	p.filter.Flush(func(r *core.Record) {
		if t, ok := p.metrics[r.Series]; ok {
			b.add(t, r)
		}
	})
	return b.out
}

var variable = regexp.MustCompile(`[0-9a-fA-F]{8,}|[0-9]+(\.[0-9]+)?`)

// LogTemplate masks variable tokens (numbers, hex ids) so that log records
// of one template share a series and collapse on the dedup rung. Template
// mining proper (Drain) and similarity clustering belong to the cold path.
func LogTemplate(body string) string { return variable.ReplaceAllString(body, "<*>") }

// ProcessLogs judges log records per template; every record of a template
// is a sample of value 1, so floods collapse to runs with counts.
func (p *Processor) ProcessLogs(_ context.Context, ld plog.Logs) (out plog.Logs, err error) {
	p.mu.Lock()
	defer p.mu.Unlock()
	defer func() {
		if rec := recover(); rec != nil {
			p.Panics++
			p.filter = core.New(p.cfg.coreConfig())
			out, err = ld, nil
		}
	}()
	res := plog.NewLogs()
	slots := map[*logTemplate]plog.LogRecordSlice{}
	arrival := p.now().UnixNano()
	emit := func(r *core.Record) {
		t, ok := p.logs[r.Series]
		if !ok {
			return
		}
		sl, ok := slots[t]
		if !ok {
			rl := res.ResourceLogs().AppendEmpty()
			t.resource.CopyTo(rl.Resource())
			s := rl.ScopeLogs().AppendEmpty()
			t.scope.CopyTo(s.Scope())
			sl = s.LogRecords()
			slots[t] = sl
		}
		lr := sl.AppendEmpty()
		t.last.CopyTo(lr)
		SetVerdict(lr.Attributes(), r)
	}
	p.filter.Tick(arrival, emit)
	for i := 0; i < ld.ResourceLogs().Len(); i++ {
		rl := ld.ResourceLogs().At(i)
		for j := 0; j < rl.ScopeLogs().Len(); j++ {
			sl := rl.ScopeLogs().At(j)
			for k := 0; k < sl.LogRecords().Len(); k++ {
				lr := sl.LogRecords().At(k)
				tmpl := LogTemplate(lr.Body().AsString()) + "|" + lr.SeverityText()
				id := seriesID(rl.Resource().Attributes())(tmpl)
				t, ok := p.logs[id]
				if !ok {
					t = &logTemplate{resource: pcommon.NewResource(), scope: pcommon.NewInstrumentationScope(), last: plog.NewLogRecord()}
					rl.Resource().CopyTo(t.resource)
					sl.Scope().CopyTo(t.scope)
					p.logs[id] = t
				}
				lr.CopyTo(t.last)
				ts := int64(lr.Timestamp())
				if ts == 0 {
					ts = int64(lr.ObservedTimestamp())
				}
				s := core.Sample{Series: id, EventNs: ts, ArrivalNs: arrival, Value: 1, Kind: core.Gauge}
				p.filter.Observe(&s, emit)
			}
		}
	}
	return res, nil
}
