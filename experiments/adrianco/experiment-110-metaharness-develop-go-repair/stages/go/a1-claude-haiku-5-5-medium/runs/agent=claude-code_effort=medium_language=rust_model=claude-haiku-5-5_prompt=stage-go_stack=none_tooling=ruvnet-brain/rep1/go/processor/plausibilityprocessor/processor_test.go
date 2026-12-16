package plausibilityprocessor

import (
	"context"
	"math"
	"testing"
	"time"

	"go.opentelemetry.io/collector/component/componenttest"
	"go.opentelemetry.io/collector/consumer/consumertest"
	"go.opentelemetry.io/collector/pdata/pcommon"
	"go.opentelemetry.io/collector/pdata/pmetric"
	"go.opentelemetry.io/collector/processor/processortest"

	core "plausibility/core"
)

// point is one gauge data point for the test helpers.
type point struct {
	ts    time.Time
	value float64
	attrs map[string]string
}

func gaugeMetrics(name string, pts ...point) pmetric.Metrics {
	md := pmetric.NewMetrics()
	rm := md.ResourceMetrics().AppendEmpty()
	rm.Resource().Attributes().PutStr("service.name", "api")
	sm := rm.ScopeMetrics().AppendEmpty()
	sm.Scope().SetName("test-scope")
	m := sm.Metrics().AppendEmpty()
	m.SetName(name)
	m.SetUnit("ms")
	dps := m.SetEmptyGauge().DataPoints()
	for _, p := range pts {
		dp := dps.AppendEmpty()
		dp.SetTimestamp(pcommon.NewTimestampFromTime(p.ts))
		dp.SetDoubleValue(p.value)
		for k, v := range p.attrs {
			dp.Attributes().PutStr(k, v)
		}
	}
	return md
}

// verdictOf reads the plausibility attributes of a data point.
type verdictOf struct {
	flags, confidence, suppressed int64
	action, rung, kind            string
}

func readVerdict(t *testing.T, dp pmetric.NumberDataPoint) verdictOf {
	t.Helper()
	a := dp.Attributes()
	get := func(k string) pcommon.Value {
		v, ok := a.Get(k)
		if !ok {
			t.Fatalf("data point lacks attribute %s", k)
		}
		return v
	}
	return verdictOf{
		flags:      get(AttrFlags).Int(),
		confidence: get(AttrConfidence).Int(),
		suppressed: get(AttrSuppressed).Int(),
		action:     get(AttrAction).Str(),
		rung:       get(AttrRung).Str(),
		kind:       get(AttrKind).Str(),
	}
}

func newTestProcessor(t *testing.T, cfg *Config, next *consumertest.MetricsSink) *hotProcessor {
	t.Helper()
	p, err := newProcessor(cfg)
	if err != nil {
		t.Fatal(err)
	}
	p.next = next
	return p
}

func testConfig() *Config {
	return createDefaultConfig().(*Config)
}

func TestCleanPointIsPassedWithVerdict(t *testing.T) {
	next := new(consumertest.MetricsSink)
	p := newTestProcessor(t, testConfig(), next)
	now := time.Now()
	p.clock = func() int64 { return now.UnixNano() }

	out, err := p.consume(context.Background(), gaugeMetrics("cpu", point{ts: now.Add(-time.Millisecond), value: 42, attrs: map[string]string{"zone": "a"}}))
	if err != nil {
		t.Fatal(err)
	}
	if out.DataPointCount() != 1 {
		t.Fatalf("data points %d", out.DataPointCount())
	}
	m := out.ResourceMetrics().At(0).ScopeMetrics().At(0).Metrics().At(0)
	if m.Name() != "cpu" || m.Unit() != "ms" {
		t.Errorf("metric %q unit %q", m.Name(), m.Unit())
	}
	dp := m.Gauge().DataPoints().At(0)
	if dp.DoubleValue() != 42 {
		t.Errorf("value %v", dp.DoubleValue())
	}
	if v, _ := dp.Attributes().Get("zone"); v.Str() != "a" {
		t.Error("original attribute lost")
	}
	v := readVerdict(t, dp)
	if v.flags != 0 || v.confidence != 255 || v.action != "pass" || v.rung != "pass" || v.kind != "sample" {
		t.Errorf("verdict %+v", v)
	}
	if got := out.ResourceMetrics().At(0).Resource().Attributes().Len(); got != 1 {
		t.Errorf("resource attributes copied %d", got)
	}
}

func TestNaNIsCorruptedAndAnnotated(t *testing.T) {
	next := new(consumertest.MetricsSink)
	p := newTestProcessor(t, testConfig(), next)
	now := time.Now()
	p.clock = func() int64 { return now.UnixNano() }
	out, _ := p.consume(context.Background(), gaugeMetrics("cpu", point{ts: now, value: math.NaN()}))
	v := readVerdict(t, out.ResourceMetrics().At(0).ScopeMetrics().At(0).Metrics().At(0).Gauge().DataPoints().At(0))
	if v.flags != int64(core.FlagCorrupted) || v.action != "annotate" || v.confidence != 63 {
		t.Errorf("verdict %+v (want corrupted, annotate, confidence 63)", v)
	}
}

// Every sample is accounted for: the output's Σ(1 + suppressed) over non-missing records
// equals the input count, and a burst is compressed by the ladder (ADR 6).
func TestBurstIsAccountedAndCompressed(t *testing.T) {
	next := new(consumertest.MetricsSink)
	p := newTestProcessor(t, testConfig(), next)
	start := time.Now()
	p.clock = func() int64 { return start.UnixNano() }

	const n = 2000
	var pts []point
	for i := 0; i < n; i++ {
		pts = append(pts, point{ts: start.Add(-time.Duration(n-i) * time.Microsecond), value: float64(i % 3)})
	}
	// The collector forwards what consume returns; the test does the same.
	out, err := p.consume(context.Background(), gaugeMetrics("rps", pts...))
	if err != nil {
		t.Fatal(err)
	}
	if err := next.ConsumeMetrics(context.Background(), out); err != nil {
		t.Fatal(err)
	}
	if err := p.shutdown(context.Background()); err != nil {
		t.Fatal(err)
	}

	var weight int64
	var dps int
	for _, md := range next.AllMetrics() {
		rms := md.ResourceMetrics()
		for i := 0; i < rms.Len(); i++ {
			ms := rms.At(i).ScopeMetrics()
			for j := 0; j < ms.Len(); j++ {
				mets := ms.At(j).Metrics()
				for k := 0; k < mets.Len(); k++ {
					dpts := mets.At(k).Gauge().DataPoints()
					for x := 0; x < dpts.Len(); x++ {
						dps++
						v := readVerdict(t, dpts.At(x))
						if v.kind != "missing" {
							weight += 1 + v.suppressed
						}
					}
				}
			}
		}
	}
	if weight != n {
		t.Fatalf("accounted %d of %d samples", weight, n)
	}
	if dps >= n/4 {
		t.Fatalf("burst not compressed: %d data points for %d samples", dps, n)
	}
}

func TestSilentSeriesEmitsMissing(t *testing.T) {
	next := new(consumertest.MetricsSink)
	p := newTestProcessor(t, testConfig(), next)
	clock := int64(time.Second)
	p.clock = func() int64 { return clock }
	t0 := time.Unix(1, 0)

	if _, err := p.consume(context.Background(), gaugeMetrics("db", point{ts: t0, value: 1})); err != nil {
		t.Fatal(err)
	}
	// 40 s later another series arrives; "db" (expected 10 s, missing after 3x) is overdue.
	clock = int64(41 * time.Second)
	out, err := p.consume(context.Background(), gaugeMetrics("other", point{ts: time.Unix(41, 0), value: 2}))
	if err != nil {
		t.Fatal(err)
	}
	var found bool
	rms := out.ResourceMetrics()
	for i := 0; i < rms.Len(); i++ {
		mets := rms.At(i).ScopeMetrics().At(0).Metrics()
		for k := 0; k < mets.Len(); k++ {
			if mets.At(k).Name() != "db" {
				continue
			}
			dp := mets.At(k).Gauge().DataPoints().At(0)
			v := readVerdict(t, dp)
			if v.kind != "missing" || v.flags != int64(core.FlagMissing) || v.confidence != 0 || !math.IsNaN(dp.DoubleValue()) {
				t.Fatalf("missing record %+v value %v", v, dp.DoubleValue())
			}
			found = true
		}
	}
	if !found {
		t.Fatal("no missing record for the silent series")
	}
}

func TestConfigValidation(t *testing.T) {
	c := testConfig()
	c.MaxSeries = 0
	if c.Validate() == nil {
		t.Error("max_series 0 accepted")
	}
	c = testConfig()
	c.Window = 0
	if c.Validate() == nil {
		t.Error("window 0 accepted")
	}
}

// The factory and the Collector lifecycle: create, start, consume, shut down.
func TestFactoryEndToEnd(t *testing.T) {
	f := NewFactory()
	sink := new(consumertest.MetricsSink)
	proc, err := f.CreateMetrics(context.Background(), processortest.NewNopSettings(Type), testConfig(), sink)
	if err != nil {
		t.Fatal(err)
	}
	ctx := context.Background()
	if err := proc.Start(ctx, componenttest.NewNopHost()); err != nil {
		t.Fatal(err)
	}
	if err := proc.ConsumeMetrics(ctx, gaugeMetrics("cpu", point{ts: time.Now(), value: 7})); err != nil {
		t.Fatal(err)
	}
	if err := proc.Shutdown(ctx); err != nil {
		t.Fatal(err)
	}
	if len(sink.AllMetrics()) == 0 {
		t.Fatal("nothing reached the next consumer")
	}
}

// A panicking filter must not crash the pipeline: each affected data point is forwarded
// unchanged with the UNCHECKED flag (R25 fail open).
func TestPanickingFilterPassesUnchecked(t *testing.T) {
	next := new(consumertest.MetricsSink)
	p := newTestProcessor(t, testConfig(), next)
	now := time.Now()
	p.clock = func() int64 { return now.UnixNano() }
	p.observe = func(core.Sample, core.Emit) { panic("injected filter failure") }

	out, err := p.consume(context.Background(), gaugeMetrics("cpu",
		point{ts: now, value: 7, attrs: map[string]string{"zone": "a"}},
		point{ts: now, value: 9, attrs: map[string]string{"zone": "b"}},
	))
	if err != nil {
		t.Fatalf("consume failed: %v", err)
	}
	if out.DataPointCount() != 2 {
		t.Fatalf("data points %d, want 2 (every input passed)", out.DataPointCount())
	}
	// Each series is its own output metric.
	ms := out.ResourceMetrics().At(0).ScopeMetrics().At(0).Metrics()
	if ms.Len() != 2 {
		t.Fatalf("metrics %d, want 2 (one per series)", ms.Len())
	}
	for i, want := range []float64{7, 9} {
		dp := ms.At(i).Gauge().DataPoints().At(0)
		if dp.DoubleValue() != want {
			t.Errorf("point %d value %v, want %v", i, dp.DoubleValue(), want)
		}
		v := readVerdict(t, dp)
		if v.flags != int64(core.FlagUnchecked) || v.action != "pass" || v.rung != "pass" || v.kind != "sample" {
			t.Errorf("point %d verdict %+v, want unchecked pass sample", i, v)
		}
		if v.confidence != 223 { // 255 minus the UNCHECKED penalty (32)
			t.Errorf("point %d confidence %d, want 223", i, v.confidence)
		}
	}
	if z, _ := ms.At(0).Gauge().DataPoints().At(0).Attributes().Get("zone"); z.Str() != "a" {
		t.Error("original attribute lost on fallback point")
	}
}

// A panic after the filter has emitted a record must not duplicate the point: the
// buffered output is discarded and the sample is passed once, UNCHECKED.
func TestPanicAfterEmitIsNotDuplicated(t *testing.T) {
	next := new(consumertest.MetricsSink)
	p := newTestProcessor(t, testConfig(), next)
	now := time.Now()
	p.clock = func() int64 { return now.UnixNano() }
	p.observe = func(s core.Sample, emit core.Emit) {
		emit(&core.Record{Kind: core.RecordSample, Series: s.Series, EventNs: s.EventNs, Value: s.Value, Count: 1})
		panic("failure after emit")
	}

	out, err := p.consume(context.Background(), gaugeMetrics("cpu", point{ts: now, value: 3}))
	if err != nil {
		t.Fatal(err)
	}
	if out.DataPointCount() != 1 {
		t.Fatalf("data points %d, want exactly 1", out.DataPointCount())
	}
	v := readVerdict(t, out.ResourceMetrics().At(0).ScopeMetrics().At(0).Metrics().At(0).Gauge().DataPoints().At(0))
	if v.flags != int64(core.FlagUnchecked) {
		t.Errorf("flags %d, want UNCHECKED", v.flags)
	}
}

// A panic in the time-driven close must not fail the batch; the judged points are kept.
func TestTickPanicDoesNotFailConsume(t *testing.T) {
	next := new(consumertest.MetricsSink)
	p := newTestProcessor(t, testConfig(), next)
	now := time.Now()
	p.clock = func() int64 { return now.UnixNano() }
	p.tick = func(int64, core.Emit) { panic("injected tick failure") }

	out, err := p.consume(context.Background(), gaugeMetrics("cpu", point{ts: now, value: 1}))
	if err != nil {
		t.Fatalf("consume failed: %v", err)
	}
	if out.DataPointCount() != 1 {
		t.Fatalf("data points %d, want 1", out.DataPointCount())
	}
	v := readVerdict(t, out.ResourceMetrics().At(0).ScopeMetrics().At(0).Metrics().At(0).Gauge().DataPoints().At(0))
	if v.flags != 0 || v.action != "pass" {
		t.Errorf("verdict %+v, want clean pass (filter observe still ran)", v)
	}
}
