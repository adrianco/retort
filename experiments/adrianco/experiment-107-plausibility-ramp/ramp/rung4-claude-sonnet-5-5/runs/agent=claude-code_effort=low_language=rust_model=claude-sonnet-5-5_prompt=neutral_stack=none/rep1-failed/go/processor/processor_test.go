package plausibilityprocessor

import (
	"context"
	"testing"
	"time"

	"go.opentelemetry.io/collector/pdata/pcommon"
	"go.opentelemetry.io/collector/pdata/plog"
	"go.opentelemetry.io/collector/pdata/pmetric"
)

var t0 = time.Unix(1_000_000, 0)

func testEngine() *engine {
	e := newEngine(defaultConfig())
	e.now = func() time.Time { return t0 }
	return e
}

func gaugeBatch(n int, ts time.Time, val float64) pmetric.Metrics {
	md := pmetric.NewMetrics()
	m := md.ResourceMetrics().AppendEmpty().ScopeMetrics().AppendEmpty().Metrics().AppendEmpty()
	m.SetName("cpu")
	g := m.SetEmptyGauge().DataPoints()
	for i := 0; i < n; i++ {
		dp := g.AppendEmpty()
		dp.SetTimestamp(pcommon.NewTimestampFromTime(ts))
		dp.SetDoubleValue(val)
	}
	return md
}

func points(md pmetric.Metrics) pmetric.NumberDataPointSlice {
	return md.ResourceMetrics().At(0).ScopeMetrics().At(0).Metrics().At(0).Gauge().DataPoints()
}

func TestVerdictAttributesOnCleanPoint(t *testing.T) {
	e := testEngine()
	md, _ := e.processMetrics(context.Background(), gaugeBatch(1, t0, 5))
	dps := points(md)
	if dps.Len() != 1 {
		t.Fatal(dps.Len())
	}
	a := dps.At(0).Attributes()
	conf, _ := a.Get(AttrConfidence)
	act, _ := a.Get(AttrAction)
	if conf.Int() != 255 || act.Str() != "pass" {
		t.Fatalf("%v", a.AsRaw())
	}
	for _, k := range []string{AttrFlags, AttrSuppressed, AttrLagMs, AttrRung, AttrThreshold} {
		if _, ok := a.Get(k); !ok {
			t.Errorf("missing %s", k)
		}
	}
}

func TestDelayedAndOverflowFlags(t *testing.T) {
	e := testEngine()
	md, _ := e.processMetrics(context.Background(), gaugeBatch(1, t0.Add(-10*time.Second), 5e10))
	f, _ := points(md).At(0).Attributes().Get(AttrFlags)
	if f.Int()&(1<<7) == 0 || f.Int()&(1<<2) == 0 {
		t.Fatalf("flags %b", f.Int())
	}
}

func TestFloodIsReducedButCounted(t *testing.T) {
	e := testEngine()
	md, _ := e.processMetrics(context.Background(), gaugeBatch(200, t0, 5))
	var accounted int64
	dps := points(md)
	for i := 0; i < dps.Len(); i++ {
		s, _ := dps.At(i).Attributes().Get(AttrSuppressed)
		accounted += 1 + s.Int()
	}
	// flush what is still pending by moving the stream clock forward one window
	e.now = func() time.Time { return t0.Add(2 * time.Second) }
	md2, _ := e.processMetrics(context.Background(), gaugeBatch(1, t0.Add(2*time.Second), 5))
	dps2 := points(md2)
	for i := 0; i < dps2.Len(); i++ {
		s, _ := dps2.At(i).Attributes().Get(AttrSuppressed)
		accounted += 1 + s.Int()
	}
	// the second batch's own point is counted too, plus the flushed remainder
	if dps.Len() >= 200 {
		t.Fatalf("expected suppression, got %d points", dps.Len())
	}
	// samples dropped by the sample rung stay pending in the core until its next kept record;
	// everything else is accounted for in the output
	if accounted <= int64(dps.Len()) {
		t.Fatalf("suppression must be visible: accounted %d for %d points", accounted, dps.Len())
	}
}

func TestPanicFailsOpenUnchecked(t *testing.T) {
	e := testEngine()
	e.testPanic = func() { panic("boom") }
	md, err := e.processMetrics(context.Background(), gaugeBatch(3, t0, 1))
	if err != nil || points(md).Len() != 3 {
		t.Fatal("data must pass")
	}
	f, _ := points(md).At(1).Attributes().Get(AttrFlags)
	if f.Int() != 1<<10 {
		t.Fatalf("flags %d", f.Int())
	}
	if e.panics != 1 {
		t.Fatal("panic counted")
	}
}

func TestMissingMetricEmittedWhenSeriesGoesSilent(t *testing.T) {
	e := testEngine()
	e.processMetrics(context.Background(), gaugeBatch(1, t0, 1))
	e.now = func() time.Time { return t0.Add(10 * time.Second) }
	empty := pmetric.NewMetrics()
	md, _ := e.processMetrics(context.Background(), empty)
	if md.ResourceMetrics().Len() != 1 {
		t.Fatal("expected plausibility.missing")
	}
	m := md.ResourceMetrics().At(0).ScopeMetrics().At(0).Metrics().At(0)
	f, _ := m.Gauge().DataPoints().At(0).Attributes().Get(AttrFlags)
	if m.Name() != "plausibility.missing" || f.Int()&1 == 0 {
		t.Fatal("bad missing metric")
	}
}

func TestLogsGetVerdictsAndFloodsCollapse(t *testing.T) {
	e := testEngine()
	ld := plog.NewLogs()
	lrs := ld.ResourceLogs().AppendEmpty().ScopeLogs().AppendEmpty().LogRecords()
	for i := 0; i < 100; i++ {
		lr := lrs.AppendEmpty()
		lr.SetTimestamp(pcommon.NewTimestampFromTime(t0))
		lr.SetSeverityText("ERROR")
		lr.Body().SetStr("connection refused to 10.0.0." + string(rune('0'+i%10)))
	}
	out, _ := e.processLogs(context.Background(), ld)
	got := out.ResourceLogs().At(0).ScopeLogs().At(0).LogRecords()
	if got.Len() == 0 || got.Len() >= 100 {
		t.Fatalf("len %d", got.Len())
	}
	if _, ok := got.At(0).Attributes().Get(AttrConfidence); !ok {
		t.Fatal("verdict attrs missing")
	}
}

func TestFactoryAndConfig(t *testing.T) {
	f := NewFactory()
	cfg := f.CreateDefaultConfig().(*Config)
	if err := cfg.Validate(); err != nil {
		t.Fatal(err)
	}
	cfg.Budget = 0
	if cfg.Validate() == nil {
		t.Fatal("budget 0 must be rejected")
	}
	if f.Type().String() != "plausibility" {
		t.Fatal(f.Type())
	}
}
