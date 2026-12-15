// Package plausibilityprocessor is the OpenTelemetry Collector processor that
// attaches a plausibility verdict (ADR 2) to every metric data point and log
// record, using the native Go hot path in go/core.
package plausibilityprocessor

import (
	"context"
	"hash/fnv"
	"sort"
	"strings"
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

// NewFactory returns the processor factory.
func NewFactory() processor.Factory {
	return processor.NewFactory(component.MustNewType(typeStr),
		func() component.Config { return defaultConfig() },
		processor.WithMetrics(createMetrics, component.StabilityLevelDevelopment),
		processor.WithLogs(createLogs, component.StabilityLevelDevelopment))
}

// Attribute names (ADR 2).
const (
	AttrConfidence = "plausibility.confidence"
	AttrFlags      = "plausibility.flags"
	AttrAction     = "plausibility.action"
	AttrSuppressed = "plausibility.suppressed"
	AttrLagMs      = "plausibility.lag_ms"
	AttrRung       = "plausibility.rung"
	AttrThreshold  = "plausibility.threshold_version"
)

var actionNames = [...]string{"pass", "annotate", "dedup", "summarise", "sample"}
var rungNames = [...]string{"pass", "dedup", "summarise", "sample"}

type engine struct {
	mu        sync.Mutex
	core      *core.Core
	now       func() time.Time
	testPanic func() // test hook: called inside the protected region
	panics    uint64
}

func newEngine(cfg *Config) *engine {
	return &engine{core: core.New(cfg.toCore()), now: time.Now}
}

func setVerdict(m pcommon.Map, v core.Verdict) {
	m.PutInt(AttrConfidence, int64(v.Confidence))
	m.PutInt(AttrFlags, int64(v.Flags))
	m.PutStr(AttrAction, actionNames[v.Action])
	m.PutInt(AttrSuppressed, int64(v.Suppressed))
	m.PutInt(AttrLagMs, int64(v.LagMs))
	m.PutStr(AttrRung, rungNames[v.Rung])
	m.PutInt(AttrThreshold, int64(v.ThresholdVersion))
}

// setUnchecked marks data the filter could not judge (fail open, ADR 7).
func setUnchecked(m pcommon.Map) {
	setVerdict(m, core.Verdict{Confidence: core.Confidence(core.Unchecked), Action: core.ActionAnnotate,
		Flags: core.Unchecked, FormatVersion: core.FormatVersion})
}

func seriesID(parts ...string) uint64 {
	h := fnv.New64a()
	for _, p := range parts {
		h.Write([]byte(p))
		h.Write([]byte{0})
	}
	return h.Sum64()
}

func attrKey(m pcommon.Map) string {
	var kv []string
	m.Range(func(k string, v pcommon.Value) bool {
		if !strings.HasPrefix(k, "plausibility.") {
			kv = append(kv, k+"="+v.AsString())
		}
		return true
	})
	sort.Strings(kv)
	return strings.Join(kv, ",")
}

func tsNanos(ts pcommon.Timestamp, now int64) int64 {
	if ts == 0 {
		return now
	}
	return int64(ts)
}

// ---------------- metrics ----------------

func (e *engine) processMetrics(_ context.Context, md pmetric.Metrics) (pmetric.Metrics, error) {
	e.mu.Lock()
	defer e.mu.Unlock()
	now := e.now().UnixNano()
	rms := md.ResourceMetrics()
	for i := 0; i < rms.Len(); i++ {
		rm := rms.At(i)
		resKey := attrKey(rm.Resource().Attributes())
		sms := rm.ScopeMetrics()
		for j := 0; j < sms.Len(); j++ {
			sm := sms.At(j)
			ms := sm.Metrics()
			for k := 0; k < ms.Len(); k++ {
				m := ms.At(k)
				var dps pmetric.NumberDataPointSlice
				counter := false
				switch m.Type() {
				case pmetric.MetricTypeGauge:
					dps = m.Gauge().DataPoints()
				case pmetric.MetricTypeSum:
					dps = m.Sum().DataPoints()
					counter = m.Sum().IsMonotonic()
				default:
					continue
				}
				e.protectedNumbers(dps, resKey+"|"+sm.Scope().Name()+"|"+m.Name(), counter, now)
			}
		}
	}
	// stream time advances with the batch: report series that went silent
	var missing []core.Record
	e.core.Tick(now, func(r *core.Record) { missing = append(missing, *r) })
	if len(missing) > 0 {
		rm := md.ResourceMetrics().AppendEmpty()
		mm := rm.ScopeMetrics().AppendEmpty().Metrics().AppendEmpty()
		mm.SetName("plausibility.missing")
		g := mm.SetEmptyGauge().DataPoints()
		for _, r := range missing {
			dp := g.AppendEmpty()
			dp.SetTimestamp(pcommon.Timestamp(r.A))
			dp.SetDoubleValue(float64(r.Series >> 11)) // identifies the series; see attribute below
			dp.Attributes().PutStr("plausibility.series", u64s(r.Series))
			setVerdict(dp.Attributes(), r.Verdict)
		}
	}
	return md, nil
}

func u64s(n uint64) string {
	if n == 0 {
		return "0"
	}
	var b [20]byte
	i := len(b)
	for n > 0 {
		i--
		b[i] = byte('0' + n%10)
		n /= 10
	}
	return string(b[i:])
}

// protectedNumbers judges every point of one metric; on a panic the metric's
// original points pass through marked UNCHECKED.
func (e *engine) protectedNumbers(dps pmetric.NumberDataPointSlice, prefix string, counter bool, now int64) {
	out := pmetric.NewNumberDataPointSlice()
	ok := func() (ok bool) {
		defer func() {
			if r := recover(); r != nil {
				e.panics++
				ok = false
			}
		}()
		if e.testPanic != nil {
			e.testPanic()
		}
		for i := 0; i < dps.Len(); i++ {
			dp := dps.At(i)
			var v float64
			if dp.ValueType() == pmetric.NumberDataPointValueTypeInt {
				v = float64(dp.IntValue())
			} else {
				v = dp.DoubleValue()
			}
			s := core.Sample{Series: seriesID(prefix, attrKey(dp.Attributes())), T: tsNanos(dp.Timestamp(), now), A: now, Value: v, Counter: counter}
			e.core.Observe(&s, func(r *core.Record) {
				nd := out.AppendEmpty()
				dp.CopyTo(nd)
				if r.Kind != core.KindSample {
					nd.SetStartTimestamp(pcommon.Timestamp(r.TFirst))
					nd.SetTimestamp(pcommon.Timestamp(r.T))
					nd.SetDoubleValue(r.Value)
					nd.Attributes().PutInt("plausibility.count", int64(r.Count))
					nd.Attributes().PutDouble("plausibility.sum", r.Sum)
				}
				setVerdict(nd.Attributes(), r.Verdict)
			})
		}
		return true
	}()
	if ok {
		out.CopyTo(dps)
		return
	}
	for i := 0; i < dps.Len(); i++ {
		setUnchecked(dps.At(i).Attributes())
	}
}

// ---------------- logs ----------------

// template replaces digits so that similar messages share a series (fingerprint).
func template(s string) string {
	b := []byte(s)
	for i, c := range b {
		if c >= '0' && c <= '9' {
			b[i] = '*'
		}
	}
	return string(b)
}

func (e *engine) processLogs(_ context.Context, ld plog.Logs) (plog.Logs, error) {
	e.mu.Lock()
	defer e.mu.Unlock()
	now := e.now().UnixNano()
	rls := ld.ResourceLogs()
	for i := 0; i < rls.Len(); i++ {
		rl := rls.At(i)
		resKey := attrKey(rl.Resource().Attributes())
		sls := rl.ScopeLogs()
		for j := 0; j < sls.Len(); j++ {
			sl := sls.At(j)
			e.protectedLogs(sl.LogRecords(), resKey+"|"+sl.Scope().Name(), now)
		}
	}
	return ld, nil
}

func (e *engine) protectedLogs(lrs plog.LogRecordSlice, prefix string, now int64) {
	out := plog.NewLogRecordSlice()
	ok := func() (ok bool) {
		defer func() {
			if r := recover(); r != nil {
				e.panics++
				ok = false
			}
		}()
		if e.testPanic != nil {
			e.testPanic()
		}
		for i := 0; i < lrs.Len(); i++ {
			lr := lrs.At(i)
			s := core.Sample{Series: seriesID(prefix, lr.SeverityText(), template(lr.Body().AsString())),
				T: tsNanos(lr.Timestamp(), now), A: now, Value: 1}
			e.core.Observe(&s, func(r *core.Record) {
				nl := out.AppendEmpty()
				lr.CopyTo(nl)
				if r.Kind != core.KindSample {
					nl.SetTimestamp(pcommon.Timestamp(r.T))
					nl.Attributes().PutInt("plausibility.count", int64(r.Count))
				}
				setVerdict(nl.Attributes(), r.Verdict)
			})
		}
		return true
	}()
	if ok {
		out.CopyTo(lrs)
		return
	}
	for i := 0; i < lrs.Len(); i++ {
		setUnchecked(lrs.At(i).Attributes())
	}
}

func createMetrics(ctx context.Context, set processor.Settings, cfg component.Config, next consumer.Metrics) (processor.Metrics, error) {
	e := newEngine(cfg.(*Config))
	return processorhelper.NewMetrics(ctx, set, cfg, next, e.processMetrics, processorhelper.WithCapabilities(consumer.Capabilities{MutatesData: true}))
}

func createLogs(ctx context.Context, set processor.Settings, cfg component.Config, next consumer.Logs) (processor.Logs, error) {
	e := newEngine(cfg.(*Config))
	return processorhelper.NewLogs(ctx, set, cfg, next, e.processLogs, processorhelper.WithCapabilities(consumer.Capabilities{MutatesData: true}))
}
