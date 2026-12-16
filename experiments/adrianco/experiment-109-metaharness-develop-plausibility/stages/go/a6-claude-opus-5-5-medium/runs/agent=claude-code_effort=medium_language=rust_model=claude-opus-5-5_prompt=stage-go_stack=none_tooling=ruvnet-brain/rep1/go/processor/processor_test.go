package plausibilityprocessor

import (
	"context"
	"math"
	"path/filepath"
	"testing"
	"time"

	"go.opentelemetry.io/collector/component"
	"go.opentelemetry.io/collector/confmap/confmaptest"
	"go.opentelemetry.io/collector/consumer/consumertest"
	"go.opentelemetry.io/collector/pdata/pcommon"
	"go.opentelemetry.io/collector/pdata/plog"
	"go.opentelemetry.io/collector/pdata/pmetric"
	"go.opentelemetry.io/collector/processor/processortest"

	"plausibility/go/core"
)

const (
	S  = int64(time.Second)
	MS = int64(time.Millisecond)
)

func f64(v float64) *float64 { return &v }

func testConfig() *Config {
	c := createDefaultConfig()
	c.TickInterval = 0
	c.TickOnBatch = false
	c.WireVerdict = true
	c.Defaults.ExpectedInterval = time.Second
	c.Metrics = map[string]SeriesSettings{
		"cpu":      {Kind: "gauge", Min: f64(0), Max: f64(100), MaxStep: f64(60)},
		"requests": {}, // auto: a cumulative monotonic sum is a counter
	}
	return c
}

type point struct {
	name    string
	counter bool
	event   int64
	value   float64
	attrs   map[string]any
}

func batch(ps ...point) pmetric.Metrics {
	md := pmetric.NewMetrics()
	rm := md.ResourceMetrics().AppendEmpty()
	rm.Resource().Attributes().PutStr("service.name", "api")
	sm := rm.ScopeMetrics().AppendEmpty()
	for _, p := range ps {
		m := sm.Metrics().AppendEmpty()
		m.SetName(p.name)
		var dp pmetric.NumberDataPoint
		if p.counter {
			s := m.SetEmptySum()
			s.SetIsMonotonic(true)
			s.SetAggregationTemporality(pmetric.AggregationTemporalityCumulative)
			dp = s.DataPoints().AppendEmpty()
		} else {
			dp = m.SetEmptyGauge().DataPoints().AppendEmpty()
		}
		dp.SetTimestamp(pcommon.Timestamp(p.event))
		dp.SetDoubleValue(p.value)
		_ = dp.Attributes().FromRaw(p.attrs)
	}
	return md
}

// each visits every number data point.
func each(md pmetric.Metrics, fn func(m pmetric.Metric, dp pmetric.NumberDataPoint)) {
	for i := 0; i < md.ResourceMetrics().Len(); i++ {
		sms := md.ResourceMetrics().At(i).ScopeMetrics()
		for j := 0; j < sms.Len(); j++ {
			ms := sms.At(j).Metrics()
			for k := 0; k < ms.Len(); k++ {
				m := ms.At(k)
				var dps pmetric.NumberDataPointSlice
				switch m.Type() {
				case pmetric.MetricTypeGauge:
					dps = m.Gauge().DataPoints()
				case pmetric.MetricTypeSum:
					dps = m.Sum().DataPoints()
				default:
					continue
				}
				for l := 0; l < dps.Len(); l++ {
					fn(m, dps.At(l))
				}
			}
		}
	}
}

func intAttr(t *testing.T, m pcommon.Map, k string) int64 {
	t.Helper()
	v, ok := m.Get(k)
	if !ok {
		t.Fatalf("attribute %s missing in %v", k, m.AsRaw())
	}
	return v.Int()
}

func strAttr(m pcommon.Map, k string) string {
	v, _ := m.Get(k)
	return v.Str()
}

type harness struct {
	t    *testing.T
	p    *metricsProcessor
	sink *consumertest.MetricsSink
	now  int64
}

func newHarness(t *testing.T, cfg *Config) *harness {
	h := &harness{t: t, sink: new(consumertest.MetricsSink)}
	h.p = newMetricsProcessor(cfg, nil, h.sink)
	h.p.e.now = func() int64 { return h.now }
	return h
}

func (h *harness) send(arrival int64, ps ...point) pmetric.Metrics {
	h.now = arrival
	out, err := h.p.processMetrics(context.Background(), batch(ps...))
	if err != nil {
		h.t.Fatal(err)
	}
	return out
}

func (h *harness) flags(md pmetric.Metrics) uint16 {
	var f uint16
	each(md, func(_ pmetric.Metric, dp pmetric.NumberDataPoint) {
		f |= uint16(intAttr(h.t, dp.Attributes(), AttrFlags))
	})
	return f
}

func TestFactoryAndDefaultConfig(t *testing.T) {
	f := NewFactory()
	if f.Type().String() != "plausibility" {
		t.Fatal(f.Type())
	}
	cfg := f.CreateDefaultConfig().(*Config)
	if err := cfg.Validate(); err != nil {
		t.Fatal(err)
	}
	set := processortest.NewNopSettings(f.Type())
	mp, err := f.CreateMetrics(context.Background(), set, cfg, consumertest.NewNop())
	if err != nil {
		t.Fatal(err)
	}
	if !mp.Capabilities().MutatesData {
		t.Fatal("must declare MutatesData")
	}
	lp, err := f.CreateLogs(context.Background(), set, cfg, consumertest.NewNop())
	if err != nil {
		t.Fatal(err)
	}
	for _, c := range []component.Component{mp, lp} {
		if err := c.Start(context.Background(), nil); err != nil {
			t.Fatal(err)
		}
	}
	if err := mp.ConsumeMetrics(context.Background(), batch(point{name: "cpu", event: time.Now().UnixNano(), value: 3})); err != nil {
		t.Fatal(err)
	}
	for _, c := range []component.Component{mp, lp} {
		if err := c.Shutdown(context.Background()); err != nil {
			t.Fatal(err)
		}
	}
}

func TestConfigFromYAML(t *testing.T) {
	cm, err := confmaptest.LoadConf(filepath.Join("testdata", "config.yaml"))
	if err != nil {
		t.Fatal(err)
	}
	sub, err := cm.Sub("plausibility")
	if err != nil {
		t.Fatal(err)
	}
	cfg := createDefaultConfig()
	if err := sub.Unmarshal(cfg); err != nil {
		t.Fatal(err)
	}
	if err := cfg.Validate(); err != nil {
		t.Fatal(err)
	}
	if cfg.MaxSeries != 5000 || cfg.Window != 2*time.Second || cfg.SampleKeep != 5 || !cfg.WireVerdict ||
		cfg.TickInterval != 500*time.Millisecond || cfg.Logs.Budget != 20 {
		t.Fatalf("%+v", cfg)
	}
	sc := cfg.metricConfig("http.server.request.duration", core.KindCounter)
	if sc.Kind != core.KindGauge || sc.Min != 0 || sc.Max != 60000 || sc.MaxStep != 5000 ||
		sc.ExpectedIntervalNs != 15*S || sc.MaxLagNs != 3*S {
		t.Fatalf("%+v", sc)
	}
	if c := cfg.metricConfig("http.server.requests", core.KindGauge); c.Kind != core.KindCounter || c.ExpectedIntervalNs != S {
		t.Fatalf("%+v", c)
	}
	if c := cfg.metricConfig("other", core.KindCounter); c.Kind != core.KindCounter || !math.IsInf(c.Max, 1) {
		t.Fatalf("auto kind: %+v", c)
	}
	if tb := cfg.table(); tb.WindowNs != 2*S || tb.GlobalBudget != 50000 {
		t.Fatalf("%+v", tb)
	}

	bad, _ := cm.Sub("plausibility/bad")
	cfg = createDefaultConfig()
	if err := bad.Unmarshal(cfg); err != nil {
		t.Fatal(err)
	}
	if err := cfg.Validate(); err == nil {
		t.Fatal("invalid config accepted")
	}
}

func TestCleanStreamPassesWithVerdictAttributes(t *testing.T) {
	h := newHarness(t, testConfig())
	for k := int64(0); k < 10; k++ {
		out := h.send((k+1)*S+20*MS, point{name: "cpu", event: (k + 1) * S, value: 40})
		n := 0
		each(out, func(_ pmetric.Metric, dp pmetric.NumberDataPoint) {
			n++
			a := dp.Attributes()
			if intAttr(t, a, AttrConfidence) != 255 || intAttr(t, a, AttrFlags) != 0 || strAttr(a, AttrAction) != "pass" ||
				intAttr(t, a, AttrSuppressed) != 0 || intAttr(t, a, AttrLagMs) != 20 || strAttr(a, AttrRung) != "pass" ||
				intAttr(t, a, AttrThresholdVersion) != 1 {
				t.Fatalf("%v", a.AsRaw())
			}
			v, _ := a.Get(AttrVerdict)
			var b [16]byte
			copy(b[:], v.Bytes().AsRaw())
			d, err := core.DecodeVerdict(b)
			if err != nil || d.Confidence != 255 || d.LagMs != 20 {
				t.Fatalf("wire verdict %v %v", d, err)
			}
		})
		if n != 1 {
			t.Fatal("point lost")
		}
	}
}

func TestHazardsAsAttributes(t *testing.T) {
	h := newHarness(t, testConfig())
	h.send(20*MS, point{name: "requests", counter: true, event: 0, value: 100})
	h.send(S+20*MS, point{name: "requests", counter: true, event: S, value: 150})
	if f := h.flags(h.send(2*S+20*MS, point{name: "requests", counter: true, event: 2 * S, value: 3})); f&core.FlagOverflow == 0 {
		t.Fatalf("counter decrease not overflowed: %#x", f)
	}
	h.send(20*MS, point{name: "cpu", event: 0, value: 40})
	if f := h.flags(h.send(S+20*MS, point{name: "cpu", event: S, value: math.NaN()})); f&core.FlagCorrupted == 0 {
		t.Fatal("NaN not corrupted")
	}
	if f := h.flags(h.send(2*S+20*MS, point{name: "cpu", event: 2 * S, value: 101})); f&core.FlagCorrupted == 0 {
		t.Fatal("bound not corrupted")
	}
	if f := h.flags(h.send(8*S, point{name: "cpu", event: 3 * S, value: 41})); f&core.FlagDelayed == 0 {
		t.Fatal("not delayed")
	}
	// sequence attribute (hazard 5); plausibility.seq is not part of the series id
	seq := func(q int64) map[string]any { return map[string]any{"plausibility.seq": q, "zone": "a"} }
	h.send(10*S, point{name: "lat", event: 10 * S, value: 1, attrs: seq(7)})
	if f := h.flags(h.send(11*S, point{name: "lat", event: 11 * S, value: 1, attrs: seq(7)})); f&core.FlagOutOfOrder == 0 {
		t.Fatalf("duplicate seq not out of order: %#x", f)
	}
	// a different attribute value is a different series
	if f := h.flags(h.send(12*S, point{name: "lat", event: 12 * S, value: 1, attrs: map[string]any{"zone": "b", "plausibility.seq": int64(1)}})); f != 0 {
		t.Fatalf("new series flagged %#x", f)
	}
	if got := h.p.e.Stats().Series; got != 4 {
		t.Fatalf("series %d", got)
	}
}

func TestSeriesNameIgnoresPlausibilityAttributes(t *testing.T) {
	a := pcommon.NewMap()
	_ = a.FromRaw(map[string]any{"b": "2", "a": int64(1), "plausibility.flags": int64(3)})
	r := pcommon.NewMap()
	_ = r.FromRaw(map[string]any{"service.name": "api", "a": "res"})
	if n := SeriesName("m", r, a); n != "m{a=1,b=2,service.name=api}" {
		t.Fatal(n)
	}
	if n := SeriesName("api.a.requests", pcommon.NewMap()); n != "api.a.requests" {
		t.Fatal(n)
	}
}

// A burst climbs the ladder: absorbed points are removed, aggregates appear as new
// data points, and every input point is accounted for exactly once.
func TestBurstLadderAccountingOverOTLP(t *testing.T) {
	h := newHarness(t, testConfig())
	in := 0
	var outPts int64
	rungs := map[string]bool{}
	count := func(md pmetric.Metrics) {
		each(md, func(_ pmetric.Metric, dp pmetric.NumberDataPoint) {
			a := dp.Attributes()
			if strAttr(a, AttrKind) == "missing" {
				return
			}
			outPts += 1 + intAttr(t, a, AttrSuppressed)
			rungs[strAttr(a, AttrRung)] = true
			sup := intAttr(t, a, AttrSuppressed)
			if (sup > 0) != (intAttr(t, a, AttrFlags)&int64(core.FlagSummarised) != 0) {
				t.Fatalf("summarised flag: %v", a.AsRaw())
			}
		})
	}
	for k := int64(0); k < 3; k++ {
		count(h.send(k*S, point{name: "cpu", event: k * S, value: 50}))
		in++
	}
	// 200 points in one window, in batches of 20
	for b := int64(0); b < 10; b++ {
		var ps []point
		for k := int64(0); k < 20; k++ {
			ev := 10*S + (b*20+k)*4*MS
			ps = append(ps, point{name: "cpu", event: ev, value: float64(50 + (k % 3))})
		}
		out := h.send(10*S+(b*20+19)*4*MS, ps...)
		in += 20
		count(out)
	}
	if r, _ := h.p.e.f.RungOf(core.SeriesID(SeriesName("cpu", resAttrs()))); r != core.RungSample {
		t.Fatalf("rung %v", r)
	}
	if err := h.p.shutdown(context.Background()); err != nil {
		t.Fatal(err)
	}
	for _, md := range h.sink.AllMetrics() {
		count(md)
	}
	if outPts != int64(in) {
		t.Fatalf("accounting: %d points in, %d represented out", in, outPts)
	}
	if len(rungs) != 4 {
		t.Fatalf("rungs used %v", rungs)
	}
}

func resAttrs() pcommon.Map {
	m := pcommon.NewMap()
	m.PutStr("service.name", "api")
	return m
}

func TestMissingEmittedByTick(t *testing.T) {
	h := newHarness(t, testConfig())
	for k := int64(0); k < 3; k++ {
		h.send(k*S, point{name: "cpu", event: k*S - 30*MS, value: 50, attrs: map[string]any{"host": "h1"}})
	}
	h.p.e.Tick(context.Background(), 4*S, nil)
	if h.sink.DataPointCount() != 0 {
		t.Fatal("early missing")
	}
	h.p.e.Tick(context.Background(), 5*S, nil)
	if h.sink.DataPointCount() != 1 {
		t.Fatalf("missing not emitted: %d", h.sink.DataPointCount())
	}
	each(h.sink.AllMetrics()[0], func(m pmetric.Metric, dp pmetric.NumberDataPoint) {
		a := dp.Attributes()
		if m.Name() != "cpu" || !dp.Flags().NoRecordedValue() || int64(dp.Timestamp()) != 5*S ||
			int64(dp.StartTimestamp()) != 2*S-30*MS || strAttr(a, AttrKind) != "missing" ||
			intAttr(t, a, AttrFlags) != int64(core.FlagMissing) || intAttr(t, a, AttrConfidence) != 0 ||
			strAttr(a, "host") != "h1" {
			t.Fatalf("%s %v", m.Name(), a.AsRaw())
		}
	})
	// a staleness marker coming back through the processor is not judged as a sample
	out := pmetric.NewMetrics()
	h.sink.AllMetrics()[0].CopyTo(out)
	before := h.p.e.Stats().Samples
	if _, err := h.p.processMetrics(context.Background(), out); err != nil {
		t.Fatal(err)
	}
	if h.p.e.Stats().Samples != before {
		t.Fatal("staleness marker observed as a sample")
	}
}

func TestBackgroundTickerAndTickOnBatch(t *testing.T) {
	cfg := testConfig()
	cfg.TickInterval = 5 * time.Millisecond
	h := newHarness(t, cfg)
	h.send(0, point{name: "cpu", event: 0, value: 1})
	h.now = 10 * S
	_ = h.p.start(context.Background(), nil)
	deadline := time.Now().Add(2 * time.Second)
	for h.sink.DataPointCount() == 0 && time.Now().Before(deadline) {
		time.Sleep(5 * time.Millisecond)
	}
	_ = h.p.shutdown(context.Background())
	if h.sink.DataPointCount() != 1 {
		t.Fatalf("ticker did not emit missing: %d", h.sink.DataPointCount())
	}

	cfg = testConfig()
	cfg.TickOnBatch = true
	h = newHarness(t, cfg)
	h.send(0, point{name: "cpu", event: 0, value: 1})
	out := h.send(10*S, point{name: "other", event: 10 * S, value: 1})
	kinds := map[string]int{}
	each(out, func(_ pmetric.Metric, dp pmetric.NumberDataPoint) { kinds[strAttr(dp.Attributes(), AttrKind)]++ })
	if kinds["missing"] != 1 || kinds[""] != 1 {
		t.Fatalf("tick on batch: %v", kinds)
	}
}

func TestOverCapFailsOpen(t *testing.T) {
	cfg := testConfig()
	cfg.MaxSeries = 2
	h := newHarness(t, cfg)
	var fl []int64
	for _, n := range []string{"a", "b", "c", "d"} {
		each(h.send(S, point{name: n, event: S, value: 1}), func(_ pmetric.Metric, dp pmetric.NumberDataPoint) {
			fl = append(fl, intAttr(t, dp.Attributes(), AttrFlags))
		})
	}
	if len(fl) != 4 || fl[0] != 0 || fl[2] != int64(core.FlagUnchecked) || fl[3] != int64(core.FlagUnchecked) {
		t.Fatal(fl)
	}
}

func TestPanicInCoreFailsOpen(t *testing.T) {
	h := newHarness(t, testConfig())
	h.send(0, point{name: "cpu", event: 0, value: 1})
	h.p.e.testHook = func(*core.Sample) { panic("boom") }
	out := h.send(S, point{name: "cpu", event: S, value: 1}, point{name: "mem", event: S, value: 2})
	n := 0
	each(out, func(_ pmetric.Metric, dp pmetric.NumberDataPoint) {
		n++
		if intAttr(t, dp.Attributes(), AttrFlags) != int64(core.FlagUnchecked) || strAttr(dp.Attributes(), AttrAction) != "annotate" {
			t.Fatalf("%v", dp.Attributes().AsRaw())
		}
	})
	if n != 2 {
		t.Fatalf("data lost on panic: %d points", n)
	}
	h.p.e.testHook = nil
	if f := h.flags(h.send(2*S, point{name: "cpu", event: 2 * S, value: 1})); f != 0 {
		t.Fatalf("not recovered: %#x", f)
	}
}

func TestHistogramsPassThrough(t *testing.T) {
	h := newHarness(t, testConfig())
	md := pmetric.NewMetrics()
	m := md.ResourceMetrics().AppendEmpty().ScopeMetrics().AppendEmpty().Metrics().AppendEmpty()
	m.SetName("hist")
	m.SetEmptyHistogram().DataPoints().AppendEmpty().SetCount(3)
	out, _ := h.p.processMetrics(context.Background(), md)
	if out.DataPointCount() != 1 || h.p.e.Stats().Samples != 0 {
		t.Fatal("histogram judged or lost")
	}
}

func logBatch(n int, body string, ts int64) plog.Logs {
	ld := plog.NewLogs()
	rl := ld.ResourceLogs().AppendEmpty()
	rl.Resource().Attributes().PutStr("service.name", "payment")
	sl := rl.ScopeLogs().AppendEmpty()
	for i := 0; i < n; i++ {
		lr := sl.LogRecords().AppendEmpty()
		lr.Body().SetStr(body)
		lr.SetSeverityNumber(plog.SeverityNumberError)
		lr.SetTimestamp(pcommon.Timestamp(ts))
		lr.Attributes().PutInt("request.id", int64(i))
	}
	return ld
}

func TestLogFloodCollapses(t *testing.T) {
	cfg := testConfig()
	cfg.Logs.Budget = 5
	sink := new(consumertest.LogsSink)
	p := newLogsProcessor(cfg, nil, sink)
	now := 10 * S
	p.e.now = func() int64 { return now }
	out, err := p.processLogs(context.Background(), logBatch(100, "connection refused", 10*S-5*MS))
	if err != nil {
		t.Fatal(err)
	}
	other, _ := p.processLogs(context.Background(), logBatch(1, "card declined", 10*S-5*MS))
	if other.LogRecordCount() != 1 {
		t.Fatal("distinct body must be its own series")
	}
	_ = p.shutdown(context.Background())
	total := int64(0)
	recs := 0
	for _, ld := range append([]plog.Logs{out}, sink.AllLogs()...) {
		rls := ld.ResourceLogs()
		for i := 0; i < rls.Len(); i++ {
			sls := rls.At(i).ScopeLogs()
			for j := 0; j < sls.Len(); j++ {
				lrs := sls.At(j).LogRecords()
				for k := 0; k < lrs.Len(); k++ {
					a := lrs.At(k).Attributes()
					if lrs.At(k).Body().Str() != "connection refused" {
						t.Fatal("body lost")
					}
					total += 1 + intAttr(t, a, AttrSuppressed)
					recs++
				}
			}
		}
	}
	if total != 100 {
		t.Fatalf("accounting %d", total)
	}
	if recs >= 30 {
		t.Fatalf("flood not collapsed: %d records for 100 lines", recs)
	}
}
