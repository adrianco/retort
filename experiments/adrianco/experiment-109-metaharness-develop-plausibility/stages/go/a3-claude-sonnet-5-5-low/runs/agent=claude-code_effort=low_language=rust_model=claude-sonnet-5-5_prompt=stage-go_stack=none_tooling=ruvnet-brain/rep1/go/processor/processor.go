// Package plausibility is the OpenTelemetry Collector processor wrapping the Go hot path
// (ADR 3). Every number data point is judged by `core.Filter`; the 16-byte verdict is
// emitted as OTLP attributes (`plausibility.*`).
package plausibility

import (
	"context"
	"sort"
	"strings"
	"sync"
	"time"

	"go.opentelemetry.io/collector/component"
	"go.opentelemetry.io/collector/consumer"
	"go.opentelemetry.io/collector/pdata/pcommon"
	"go.opentelemetry.io/collector/pdata/pmetric"
	"go.opentelemetry.io/collector/processor"

	"github.com/plausibility/plausibility/go/core"
)

// Type is the component type name.
var Type = component.MustNewType("plausibility")

// Attribute keys carrying the verdict.
const (
	AttrConfidence       = "plausibility.confidence"
	AttrAction           = "plausibility.action"
	AttrRung             = "plausibility.rung"
	AttrFlags            = "plausibility.flags"
	AttrFlagNames        = "plausibility.flag_names"
	AttrSuppressed       = "plausibility.suppressed"
	AttrLagMs            = "plausibility.lag_ms"
	AttrFormatVersion    = "plausibility.format_version"
	AttrThresholdVersion = "plausibility.threshold_version"
	AttrRecordKind       = "plausibility.record_kind"
	AttrCount            = "plausibility.count"
	AttrSum              = "plausibility.sum"
	AttrMin              = "plausibility.min"
	AttrMax              = "plausibility.max"
	scopeName            = "plausibility"
)

// NewFactory returns the processor factory.
func NewFactory() processor.Factory {
	return processor.NewFactory(Type,
		func() component.Config { return DefaultConfig() },
		processor.WithMetrics(createMetrics, component.StabilityLevelDevelopment))
}

func createMetrics(_ context.Context, _ processor.Settings, cfg component.Config, next consumer.Metrics) (processor.Metrics, error) {
	return newProcessor(cfg.(*Config), next, time.Now)
}

type seriesMeta struct {
	name  string
	attrs map[string]any
	unit  string
}

type plausibilityProcessor struct {
	cfg   *Config
	next  consumer.Metrics
	clock func() time.Time

	mu   sync.Mutex
	f    *core.Filter
	meta map[uint64]*seriesMeta

	stop chan struct{}
	done chan struct{}
}

func newProcessor(cfg *Config, next consumer.Metrics, clock func() time.Time) (*plausibilityProcessor, error) {
	if err := cfg.Validate(); err != nil {
		return nil, err
	}
	return &plausibilityProcessor{cfg: cfg, next: next, clock: clock,
		f: core.NewFilter(cfg.table(), cfg.MaxSeries), meta: map[uint64]*seriesMeta{}}, nil
}

func (p *plausibilityProcessor) Capabilities() consumer.Capabilities {
	return consumer.Capabilities{MutatesData: true}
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
				_ = p.Tick(context.Background())
			}
		}
	}()
	return nil
}

func (p *plausibilityProcessor) Shutdown(ctx context.Context) error {
	if p.stop != nil {
		close(p.stop)
		<-p.done
		p.stop = nil
	}
	return p.Flush(ctx)
}

// SeriesName is the stable name of a data point's series: metric name plus sorted attributes.
func SeriesName(metric string, attrs pcommon.Map) string {
	keys := make([]string, 0, attrs.Len())
	attrs.Range(func(k string, _ pcommon.Value) bool { keys = append(keys, k); return true })
	sort.Strings(keys)
	var b strings.Builder
	b.WriteString(metric)
	b.WriteByte('{')
	for i, k := range keys {
		if i > 0 {
			b.WriteByte(',')
		}
		v, _ := attrs.Get(k)
		b.WriteString(k)
		b.WriteByte('=')
		b.WriteString(v.AsString())
	}
	b.WriteByte('}')
	return b.String()
}

func numberValue(dp pmetric.NumberDataPoint) float64 {
	if dp.ValueType() == pmetric.NumberDataPointValueTypeInt {
		return float64(dp.IntValue())
	}
	return dp.DoubleValue()
}

// ConsumeMetrics judges every number data point and forwards the batch with verdict
// attributes. Points absorbed by the spike ladder are removed; the aggregate that stands
// for them (run / summary / sampled summary) and `missing` records are appended in a
// `plausibility` scope.
func (p *plausibilityProcessor) ConsumeMetrics(ctx context.Context, md pmetric.Metrics) error {
	extras := p.judge(md)
	if md.DataPointCount() == 0 && len(extras) == 0 {
		return nil
	}
	if len(extras) > 0 {
		p.appendRecords(md, extras)
	}
	return p.next.ConsumeMetrics(ctx, md)
}

func (p *plausibilityProcessor) judge(md pmetric.Metrics) []core.Record {
	p.mu.Lock()
	defer p.mu.Unlock()
	arrival := p.clock().UnixNano()
	var extras []core.Record
	var own []core.Record
	sink := func(r *core.Record) { own = append(own, *r) }

	judgePoints := func(m pmetric.Metric, dps pmetric.NumberDataPointSlice, counter bool) {
		dps.RemoveIf(func(dp pmetric.NumberDataPoint) bool {
			if dp.Flags().NoRecordedValue() {
				return false
			}
			name := SeriesName(m.Name(), dp.Attributes())
			id := core.FNV1a64(name)
			if _, known := p.meta[id]; !known && !p.f.Contains(id) {
				p.f.Register(id, p.cfg.seriesFor(m.Name(), counter))
			}
			if p.f.Contains(id) {
				if _, ok := p.meta[id]; !ok {
					p.meta[id] = &seriesMeta{name: m.Name(), attrs: dp.Attributes().AsRaw(), unit: m.Unit()}
				}
			}
			ev := int64(dp.Timestamp())
			if ev == 0 {
				ev = arrival
			}
			own = own[:0]
			p.f.Observe(&core.Sample{Series: id, EventNs: ev, ArrivalNs: arrival, Value: numberValue(dp)}, sink)
			mine := -1
			for i := range own {
				if own[i].Kind == core.KindSample && own[i].Series == id && own[i].TFirstNs == arrival && own[i].Count == 1 && mine < 0 {
					mine = i
					continue
				}
				extras = append(extras, own[i])
			}
			if mine < 0 {
				return true // absorbed into an aggregate
			}
			SetVerdictAttributes(dp.Attributes(), &own[mine])
			return false
		})
	}
	md.ResourceMetrics().RemoveIf(func(rm pmetric.ResourceMetrics) bool {
		rm.ScopeMetrics().RemoveIf(func(sm pmetric.ScopeMetrics) bool {
			sm.Metrics().RemoveIf(func(m pmetric.Metric) bool {
				switch m.Type() {
				case pmetric.MetricTypeGauge:
					judgePoints(m, m.Gauge().DataPoints(), false)
					return m.Gauge().DataPoints().Len() == 0
				case pmetric.MetricTypeSum:
					judgePoints(m, m.Sum().DataPoints(), m.Sum().IsMonotonic())
					return m.Sum().DataPoints().Len() == 0
				}
				return false
			})
			return sm.Metrics().Len() == 0
		})
		return rm.ScopeMetrics().Len() == 0
	})
	return extras
}

// Tick advances stream time to the processor clock, forwarding `missing` records and
// closed aggregates.
func (p *plausibilityProcessor) Tick(ctx context.Context) error {
	p.mu.Lock()
	var recs []core.Record
	p.f.Tick(p.clock().UnixNano(), func(r *core.Record) { recs = append(recs, *r) })
	return p.forward(ctx, recs)
}

// Flush closes every pending aggregate and forwards the records.
func (p *plausibilityProcessor) Flush(ctx context.Context) error {
	p.mu.Lock()
	var recs []core.Record
	p.f.Flush(func(r *core.Record) { recs = append(recs, *r) })
	return p.forward(ctx, recs)
}

// forward must be called with p.mu held; it releases it.
func (p *plausibilityProcessor) forward(ctx context.Context, recs []core.Record) error {
	if len(recs) == 0 {
		p.mu.Unlock()
		return nil
	}
	md := pmetric.NewMetrics()
	p.appendRecordsLocked(md, recs)
	p.mu.Unlock()
	return p.next.ConsumeMetrics(ctx, md)
}

func (p *plausibilityProcessor) appendRecords(md pmetric.Metrics, recs []core.Record) {
	p.mu.Lock()
	defer p.mu.Unlock()
	p.appendRecordsLocked(md, recs)
}

func (p *plausibilityProcessor) appendRecordsLocked(md pmetric.Metrics, recs []core.Record) {
	rm := md.ResourceMetrics().AppendEmpty()
	sm := rm.ScopeMetrics().AppendEmpty()
	sm.Scope().SetName(scopeName)
	for i := range recs {
		r := &recs[i]
		m := sm.Metrics().AppendEmpty()
		meta := p.meta[r.Series]
		if meta == nil {
			meta = &seriesMeta{name: "plausibility.unknown_series"}
		}
		m.SetName(meta.name)
		m.SetUnit(meta.unit)
		dp := m.SetEmptyGauge().DataPoints().AppendEmpty()
		if meta.attrs != nil {
			_ = dp.Attributes().FromRaw(meta.attrs)
		}
		ts := r.EventNs
		if r.Kind == core.KindMissing {
			ts = r.TFirstNs // the deadline
			dp.SetDoubleValue(0)
			dp.SetFlags(dp.Flags().WithNoRecordedValue(true))
		} else {
			dp.SetDoubleValue(r.Value)
		}
		dp.SetTimestamp(pcommon.Timestamp(ts))
		dp.SetStartTimestamp(pcommon.Timestamp(r.TFirstNs))
		SetVerdictAttributes(dp.Attributes(), r)
	}
}

// SetVerdictAttributes writes a record's verdict (and, for aggregates, its totals) as OTLP attributes.
func SetVerdictAttributes(a pcommon.Map, r *core.Record) {
	v := &r.Verdict
	a.PutInt(AttrConfidence, int64(v.Confidence))
	a.PutStr(AttrAction, v.Action.String())
	a.PutStr(AttrRung, v.Rung.String())
	a.PutInt(AttrFlags, int64(v.Flags))
	names := a.PutEmptySlice(AttrFlagNames)
	for b := 0; b < 12; b++ {
		if v.Flags&(1<<b) != 0 {
			names.AppendEmpty().SetStr(core.FlagNames[b])
		}
	}
	a.PutInt(AttrSuppressed, int64(v.Suppressed))
	a.PutInt(AttrLagMs, int64(v.LagMs))
	a.PutInt(AttrFormatVersion, int64(v.FormatVersion))
	a.PutInt(AttrThresholdVersion, int64(v.ThresholdVersion))
	a.PutStr(AttrRecordKind, r.Kind.String())
	if r.Kind == core.KindRun || r.Kind == core.KindSummary {
		a.PutInt(AttrCount, int64(r.Count))
		a.PutDouble(AttrSum, r.Sum)
		a.PutDouble(AttrMin, r.Min)
		a.PutDouble(AttrMax, r.Max)
	}
}
