package plausibilityprocessor

import (
	"context"
	"fmt"
	"hash/fnv"
	"sort"
	"strconv"
	"strings"
	"sync"
	"time"

	"go.opentelemetry.io/collector/component"
	"go.opentelemetry.io/collector/consumer"
	"go.opentelemetry.io/collector/pdata/pcommon"
	"go.opentelemetry.io/collector/pdata/pmetric"
	"go.opentelemetry.io/collector/processor"
	"go.opentelemetry.io/collector/processor/processorhelper"

	"plausibility/core"
)

// Attribute names of the verdict (ADR 2).
const (
	attrConfidence       = "plausibility.confidence"
	attrFlags            = "plausibility.flags"
	attrAction           = "plausibility.action"
	attrSuppressed       = "plausibility.suppressed"
	attrLagMs            = "plausibility.lag_ms"
	attrRung             = "plausibility.rung"
	attrThresholdVersion = "plausibility.threshold_version"
	attrSeriesKey        = "plausibility.series_key"

	synthMetric = "plausibility.verdict"
)

var actionNames = map[uint8]string{
	core.ActionPass:      "pass",
	core.ActionDedup:     "dedup",
	core.ActionSummarise: "summarise",
	core.ActionSample:    "sample",
}

type plausProc struct {
	mu      sync.Mutex
	f       *core.Filter
	now     func() time.Time
	maxKeys int
	keys    map[uint64]string // series id to readable key, for synthetic records
	// judgeHook runs before each judgement; tests use it to exercise fail-open.
	judgeHook func()
}

func createMetrics(_ context.Context, set processor.Settings, cfg component.Config, next consumer.Metrics) (processor.Metrics, error) {
	c, ok := cfg.(*Config)
	if !ok {
		return nil, fmt.Errorf("plausibility: unexpected config type %T", cfg)
	}
	cc := c.coreConfig()
	p := &plausProc{
		f:       core.New(cc),
		now:     time.Now,
		maxKeys: cc.MaxSeries,
		keys:    make(map[uint64]string),
	}
	return processorhelper.NewMetrics(context.Background(), set, cfg, next, p.processMetrics,
		processorhelper.WithCapabilities(consumer.Capabilities{MutatesData: true}))
}

// seriesKey builds the identity of a data point: metric name, resource attributes and
// point attributes, sorted. It is hashed to the 64-bit series id the core uses.
func seriesKey(name string, res, pt pcommon.Map) string {
	var parts []string
	res.Range(func(k string, v pcommon.Value) bool {
		parts = append(parts, "r:"+k+"="+v.AsString())
		return true
	})
	pt.Range(func(k string, v pcommon.Value) bool {
		parts = append(parts, "p:"+k+"="+v.AsString())
		return true
	})
	sort.Strings(parts)
	return name + "{" + strings.Join(parts, ",") + "}"
}

func hashKey(key string) uint64 {
	h := fnv.New64a()
	_, _ = h.Write([]byte(key))
	return h.Sum64()
}

// processMetrics judges every number data point. Points whose sample is absorbed by the
// spike ladder are removed; their counts appear as plausibility.suppressed on the next
// point of the same series, so nothing is lost without being counted (SPEC.md section 7).
func (p *plausProc) processMetrics(_ context.Context, md pmetric.Metrics) (pmetric.Metrics, error) {
	p.mu.Lock()
	defer p.mu.Unlock()

	arrival := p.now().UnixNano()
	var synth []core.Record

	// Stream time advances once per batch: missing records and flushes come out here.
	var ticked []core.Record
	ticked = p.f.Tick(arrival, ticked)
	synth = append(synth, ticked...)

	rms := md.ResourceMetrics()
	for i := 0; i < rms.Len(); i++ {
		rm := rms.At(i)
		res := rm.Resource().Attributes()
		sms := rm.ScopeMetrics()
		for j := 0; j < sms.Len(); j++ {
			ms := sms.At(j).Metrics()
			for k := 0; k < ms.Len(); k++ {
				m := ms.At(k)
				name := m.Name()
				switch m.Type() {
				case pmetric.MetricTypeGauge:
					m.Gauge().DataPoints().RemoveIf(func(dp pmetric.NumberDataPoint) bool {
						return p.judge(dp, name, res, core.Gauge, arrival, &synth)
					})
				case pmetric.MetricTypeSum:
					kind := core.Gauge
					if m.Sum().IsMonotonic() {
						kind = core.Counter
					}
					m.Sum().DataPoints().RemoveIf(func(dp pmetric.NumberDataPoint) bool {
						return p.judge(dp, name, res, kind, arrival, &synth)
					})
				}
			}
		}
	}

	if len(synth) > 0 {
		p.appendSynthetic(md, synth)
	}
	return md, nil
}

// judge returns true when the point must be removed from the batch.
func (p *plausProc) judge(dp pmetric.NumberDataPoint, name string, res pcommon.Map, kind core.Kind, arrival int64, synth *[]core.Record) (remove bool) {
	defer func() {
		// Fail open (ADR 7): on any panic the point passes through marked UNCHECKED.
		if r := recover(); r != nil {
			dp.Attributes().PutInt(attrFlags, int64(core.FlagUnchecked))
			dp.Attributes().PutInt(attrConfidence, int64(core.ConfidenceFor(core.FlagUnchecked)))
			remove = false
		}
	}()
	if p.judgeHook != nil {
		p.judgeHook()
	}

	key := seriesKey(name, res, dp.Attributes())
	id := hashKey(key)
	if len(p.keys) < p.maxKeys {
		if _, seen := p.keys[id]; !seen {
			p.keys[id] = key
		}
	}

	var value float64
	if dp.ValueType() == pmetric.NumberDataPointValueTypeInt {
		value = float64(dp.IntValue())
	} else {
		value = dp.DoubleValue()
	}
	s := core.Sample{
		Series:    id,
		Kind:      kind,
		Value:     value,
		EventNs:   int64(dp.Timestamp()),
		ArrivalNs: arrival,
		Seq:       core.NoSeq,
	}
	rec, ok := p.f.Observe(s)
	if !ok {
		return true
	}
	if p.f.IncludesCurrent() {
		annotate(dp.Attributes(), rec.Verdict)
		return false
	}
	// A summary closed at a window roll covers earlier points; this point is absorbed.
	*synth = append(*synth, rec)
	return true
}

func annotate(attrs pcommon.Map, v core.Verdict) {
	attrs.PutInt(attrConfidence, int64(v.Confidence))
	attrs.PutInt(attrFlags, int64(v.Flags))
	attrs.PutStr(attrAction, actionNames[v.Action])
	attrs.PutInt(attrSuppressed, int64(v.Suppressed))
	attrs.PutInt(attrLagMs, int64(v.LagMs))
	attrs.PutStr(attrRung, strconv.Itoa(int(v.Rung)))
	attrs.PutInt(attrThresholdVersion, int64(v.ThresholdVersion))
}

// appendSynthetic adds records that do not belong to a point in this batch (missing
// records, flushed summaries) as points of one plausibility.verdict gauge.
func (p *plausProc) appendSynthetic(md pmetric.Metrics, recs []core.Record) {
	rm := md.ResourceMetrics().AppendEmpty()
	sm := rm.ScopeMetrics().AppendEmpty()
	sm.Scope().SetName("plausibility")
	m := sm.Metrics().AppendEmpty()
	m.SetName(synthMetric)
	dps := m.SetEmptyGauge().DataPoints()
	for _, r := range recs {
		dp := dps.AppendEmpty()
		dp.SetTimestamp(pcommon.Timestamp(r.LastNs))
		dp.SetDoubleValue(r.Last)
		key, ok := p.keys[r.Series]
		if ok {
			dp.Attributes().PutStr(attrSeriesKey, key)
		} else {
			dp.Attributes().PutStr(attrSeriesKey, strconv.FormatUint(r.Series, 10))
		}
		annotate(dp.Attributes(), r.Verdict)
	}
}
