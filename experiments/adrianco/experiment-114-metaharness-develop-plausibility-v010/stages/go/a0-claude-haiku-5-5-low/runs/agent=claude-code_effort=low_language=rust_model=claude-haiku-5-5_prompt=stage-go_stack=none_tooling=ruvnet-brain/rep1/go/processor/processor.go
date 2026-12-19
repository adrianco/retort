package processor

import (
	"context"
	"encoding/hex"
	"errors"
	"fmt"
	"hash/fnv"
	"sort"
	"strings"
	"sync"
	"time"

	core "plausibility/core"

	"go.opentelemetry.io/collector/component"
	"go.opentelemetry.io/collector/consumer"
	"go.opentelemetry.io/collector/pdata/pcommon"
	"go.opentelemetry.io/collector/pdata/pmetric"
	"go.opentelemetry.io/collector/processor"
	"go.uber.org/zap"
)

var errBadConfig = errors.New("plausibility: config is not a *Config")

// Attribute names written onto every checked datapoint (and onto synthetic missing datapoints).
const (
	AttrConfidence       = "plausibility.confidence"
	AttrAction           = "plausibility.action"
	AttrFlags            = "plausibility.flags"
	AttrHazards          = "plausibility.hazards"
	AttrSuppressed       = "plausibility.suppressed"
	AttrLagMs            = "plausibility.lag_ms"
	AttrRung             = "plausibility.rung"
	AttrThresholdVersion = "plausibility.threshold_version"
	AttrWire             = "plausibility.wire"
	AttrSeries           = "plausibility.series"
	AttrKind             = "plausibility.kind"

	// MissingMetric is the gauge that carries MISSING verdicts. Missing records have no
	// datapoint of their own, so they are emitted as datapoints of this metric.
	MissingMetric = "plausibility.missing"
)

// hazardNames are the flag names in bit order (DESIGN.md hazards 1 to 10, then the bookkeeping bits).
var hazardNames = [...]string{
	"MISSING", "ZEROED", "OVERFLOW", "CORRUPT", "OUT_OF_ORDER", "TOO_RAPID",
	"INFREQUENT", "DELAYED", "COORDINATION", "DEGRADATION", "UNCHECKED", "SUMMARISED",
}

func hazardList(flags uint16) string {
	var names []string
	for bit, n := range hazardNames {
		if flags&(1<<bit) != 0 {
			names = append(names, n)
		}
	}
	return strings.Join(names, ",")
}

// dpRef ties one input datapoint to the sample it became.
type dpRef struct {
	dp     pmetric.NumberDataPoint
	series uint64
	seq    uint64
}

type metricsProcessor struct {
	logger *zap.Logger
	next   consumer.Metrics
	clock  func() time.Time

	mu        sync.Mutex
	filter    *core.Filter
	seq       uint64
	names     map[uint64]string // series id -> metric name, for missing datapoints
	maxSeries int

	// Reused per batch.
	sink core.SliceSink
	refs []dpRef
}

func newMetricsProcessor(set processor.Settings, cfg *Config, next consumer.Metrics) (*metricsProcessor, error) {
	engine, err := cfg.engine()
	if err != nil {
		return nil, err
	}
	series, err := cfg.series()
	if err != nil {
		return nil, err
	}
	f, err := core.NewFilter(engine)
	if err != nil {
		return nil, err
	}
	if err := f.InstallTable(core.TableSpec{Version: 1, Default: series}); err != nil {
		return nil, err
	}
	logger := set.Logger
	if logger == nil {
		logger = zap.NewNop()
	}
	return &metricsProcessor{
		logger:    logger,
		next:      next,
		clock:     time.Now,
		filter:    f,
		names:     make(map[uint64]string),
		maxSeries: engine.MaxSeries,
	}, nil
}

// Capabilities: the processor writes attributes into the batch it was given.
func (p *metricsProcessor) Capabilities() consumer.Capabilities {
	return consumer.Capabilities{MutatesData: true}
}

func (p *metricsProcessor) Start(context.Context, component.Host) error { return nil }

func (p *metricsProcessor) Shutdown(context.Context) error { return nil }

// ConsumeMetrics checks every numeric datapoint of the batch and forwards the batch with
// verdict attributes. The filter is flushed at the end of each batch, so every datapoint's
// verdict is decided within the batch that carried it. Runs and summaries therefore cover
// samples of one batch only.
func (p *metricsProcessor) ConsumeMetrics(ctx context.Context, md pmetric.Metrics) error {
	p.mu.Lock()
	defer p.mu.Unlock()

	arrival := p.clock().UnixNano()
	p.sink = p.sink[:0]
	p.refs = p.refs[:0]

	rms := md.ResourceMetrics()
	for i := 0; i < rms.Len(); i++ {
		rm := rms.At(i)
		for j := 0; j < rm.ScopeMetrics().Len(); j++ {
			sm := rm.ScopeMetrics().At(j)
			for k := 0; k < sm.Metrics().Len(); k++ {
				p.observeMetric(rm.Resource().Attributes(), sm, sm.Metrics().At(k), arrival)
			}
		}
	}
	p.filter.Flush(&p.sink)

	p.attribute()
	p.appendMissing(md)

	return p.next.ConsumeMetrics(ctx, md)
}

// observeMetric feeds the numeric datapoints of one metric to the filter.
func (p *metricsProcessor) observeMetric(res pcommon.Map, sm pmetric.ScopeMetrics, m pmetric.Metric, arrival int64) {
	var dps pmetric.NumberDataPointSlice
	switch m.Type() {
	case pmetric.MetricTypeGauge:
		dps = m.Gauge().DataPoints()
	case pmetric.MetricTypeSum:
		dps = m.Sum().DataPoints()
	default:
		return // histograms and summaries are not plausibility-checked
	}
	for i := 0; i < dps.Len(); i++ {
		dp := dps.At(i)
		id := seriesID(res, sm.Scope().Name(), m.Name(), dp.Attributes())
		if _, ok := p.names[id]; !ok && len(p.names) < p.maxSeries {
			p.names[id] = m.Name()
		}
		p.seq++
		event := arrival
		if ts := dp.Timestamp(); ts != 0 {
			event = int64(ts)
		}
		var value float64
		switch dp.ValueType() {
		case pmetric.NumberDataPointValueTypeInt:
			value = float64(dp.IntValue())
		case pmetric.NumberDataPointValueTypeDouble:
			value = dp.DoubleValue()
		default:
			continue
		}
		p.refs = append(p.refs, dpRef{dp: dp, series: id, seq: p.seq})
		p.filter.Observe(core.Sample{
			Series:    id,
			Seq:       p.seq,
			EventNs:   event,
			ArrivalNs: arrival,
			Value:     value,
		}, &p.sink)
	}
}

// attribute writes each datapoint's verdict: the first emitted record of its series whose
// last sequence number reaches the datapoint's sequence number. A sample record covers its own
// datapoint; a run or summary covers the datapoints it absorbed; a dropped sample is absorbed
// by the record that follows it.
func (p *metricsProcessor) attribute() {
	// Non-missing records, grouped by series, in emission order.
	bySeries := make(map[uint64][]core.Record)
	for _, r := range p.sink {
		if r.Kind == core.KindMissing {
			continue
		}
		bySeries[r.Series] = append(bySeries[r.Series], r)
	}
	cursor := make(map[uint64]int, len(bySeries))
	for _, ref := range p.refs {
		recs := bySeries[ref.series]
		i := cursor[ref.series]
		for i < len(recs) && recs[i].SeqLast < ref.seq {
			i++
		}
		cursor[ref.series] = i
		if i >= len(recs) {
			continue
		}
		setVerdict(ref.dp.Attributes(), recs[i].Verdict)
		ref.dp.Attributes().PutStr(AttrKind, recs[i].Kind.String())
	}
}

// appendMissing adds the MISSING records of the batch as datapoints of MissingMetric.
func (p *metricsProcessor) appendMissing(md pmetric.Metrics) {
	var sm pmetric.ScopeMetrics
	var gauge pmetric.Gauge
	created := false
	for _, r := range p.sink {
		if r.Kind != core.KindMissing {
			continue
		}
		if !created {
			rm := md.ResourceMetrics().AppendEmpty()
			sm = rm.ScopeMetrics().AppendEmpty()
			sm.Scope().SetName(TypeName)
			m := sm.Metrics().AppendEmpty()
			m.SetName(MissingMetric)
			gauge = m.SetEmptyGauge()
			created = true
		}
		dp := gauge.DataPoints().AppendEmpty()
		dp.SetTimestamp(pcommon.Timestamp(r.TFirstNs))
		dp.SetDoubleValue(r.Value)
		dp.Attributes().PutStr(AttrSeries, fmt.Sprint(r.Series))
		if name, ok := p.names[r.Series]; ok {
			dp.Attributes().PutStr("plausibility.metric", name)
		}
		setVerdict(dp.Attributes(), r.Verdict)
	}
}

func setVerdict(attrs pcommon.Map, v core.Verdict) {
	attrs.PutInt(AttrConfidence, int64(v.Confidence))
	attrs.PutInt(AttrAction, int64(v.Action))
	attrs.PutInt(AttrFlags, int64(v.Flags))
	attrs.PutStr(AttrHazards, hazardList(v.Flags))
	attrs.PutInt(AttrSuppressed, int64(v.Suppressed))
	attrs.PutInt(AttrLagMs, int64(v.LagMs))
	attrs.PutInt(AttrRung, int64(v.Rung))
	attrs.PutInt(AttrThresholdVersion, int64(v.ThresholdVersion))
	wire := v.Bytes()
	attrs.PutStr(AttrWire, hex.EncodeToString(wire[:]))
}

// seriesID is a stable 64-bit identity of one datapoint stream: the resource and datapoint
// attributes, the scope and the metric name. FNV-1a over a canonical, sorted encoding. Two
// different streams with the same hash would share state; at 64 bits that is negligible for
// the series counts the filter holds.
func seriesID(res pcommon.Map, scope, metric string, dpAttrs pcommon.Map) uint64 {
	h := fnv.New64a()
	write := func(s string) { _, _ = h.Write([]byte(s)); _, _ = h.Write([]byte{0}) }
	write(scope)
	write(metric)
	writeMap := func(m pcommon.Map) {
		keys := make([]string, 0, m.Len())
		m.Range(func(k string, _ pcommon.Value) bool {
			keys = append(keys, k)
			return true
		})
		sort.Strings(keys)
		for _, k := range keys {
			v, _ := m.Get(k)
			write(k)
			write(v.AsString())
		}
		write("\x01")
	}
	writeMap(res)
	writeMap(dpAttrs)
	return h.Sum64()
}
