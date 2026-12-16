package processor

import (
	"context"
	"math"
	"testing"
	"time"

	"go.opentelemetry.io/collector/component"
	"go.opentelemetry.io/collector/consumer"
	"go.opentelemetry.io/collector/pdata/pcommon"
	"go.opentelemetry.io/collector/pdata/pmetric"
	"go.opentelemetry.io/collector/processor"
	"go.uber.org/zap"

	"plausibility/core"
)

// sink records what the processor forwards.
type sink struct{ batches []pmetric.Metrics }

func (s *sink) Capabilities() consumer.Capabilities { return consumer.Capabilities{} }
func (s *sink) ConsumeMetrics(_ context.Context, md pmetric.Metrics) error {
	s.batches = append(s.batches, md)
	return nil
}

type fakeClock struct{ now time.Time }

func (c *fakeClock) read() time.Time { return c.now }

func newTestProcessor(t *testing.T, next consumer.Metrics) (*metricsProcessor, *fakeClock) {
	t.Helper()
	set := processor.Settings{
		ID:                component.MustNewID(TypeStr),
		TelemetrySettings: component.TelemetrySettings{Logger: zap.NewNop()},
	}
	cfg := DefaultConfig()
	cfg.ExpectedInterval = 10 * time.Second
	p, err := newMetricsProcessor(set, cfg, next)
	if err != nil {
		t.Fatal(err)
	}
	clk := &fakeClock{now: time.Unix(1_000, 0)}
	p.clock = clk.read
	return p, clk
}

// gaugeBatch builds one batch with one gauge series "cpu" carrying the given values,
// event time one second apart ending at the clock time.
func gaugeBatch(name string, event time.Time, values ...float64) pmetric.Metrics {
	md := pmetric.NewMetrics()
	m := md.ResourceMetrics().AppendEmpty().ScopeMetrics().AppendEmpty().Metrics().AppendEmpty()
	m.SetName(name)
	dps := m.SetEmptyGauge().DataPoints()
	for _, v := range values {
		dp := dps.AppendEmpty()
		dp.SetTimestamp(pcommon.NewTimestampFromTime(event))
		dp.SetDoubleValue(v)
		dp.Attributes().PutStr("zone", "a")
	}
	return md
}

func dataPoints(md pmetric.Metrics) []pmetric.NumberDataPoint {
	var out []pmetric.NumberDataPoint
	ms := md.ResourceMetrics().At(0).ScopeMetrics().At(0).Metrics()
	for i := 0; i < ms.Len(); i++ {
		dps := ms.At(i).Gauge().DataPoints()
		for j := 0; j < dps.Len(); j++ {
			out = append(out, dps.At(j))
		}
	}
	return out
}

func TestCleanPointIsAnnotatedAndForwarded(t *testing.T) {
	next := &sink{}
	p, clk := newTestProcessor(t, next)
	md := gaugeBatch("cpu", clk.now, 42)
	if err := p.ConsumeMetrics(context.Background(), md); err != nil {
		t.Fatal(err)
	}
	if len(next.batches) != 1 {
		t.Fatal("batch not forwarded")
	}
	attrs := dataPoints(next.batches[0])[0].Attributes()
	want := map[string]any{
		AttrConfidence:       int64(255),
		AttrAction:           "pass",
		AttrFlags:            int64(0),
		AttrHazards:          "",
		AttrRung:             "pass",
		AttrSuppressed:       int64(0),
		AttrLagMs:            int64(0),
		AttrThresholdVersion: int64(1),
		"zone":               "a", // the source attribute is kept
	}
	for k, v := range want {
		got, ok := attrs.Get(k)
		if !ok {
			t.Errorf("attribute %s missing", k)
			continue
		}
		if gv := got.AsRaw(); gv != v {
			t.Errorf("%s = %v, want %v", k, gv, v)
		}
	}
	if attrs.Len() != len(want) {
		t.Errorf("%d attributes, want %d", attrs.Len(), len(want))
	}
}

func TestCorruptValueIsFlagged(t *testing.T) {
	next := &sink{}
	p, clk := newTestProcessor(t, next)
	md := gaugeBatch("cpu", clk.now, math.NaN())
	if err := p.ConsumeMetrics(context.Background(), md); err != nil {
		t.Fatal(err)
	}
	attrs := dataPoints(next.batches[0])[0].Attributes()
	conf, _ := attrs.Get(AttrConfidence)
	hz, _ := attrs.Get(AttrHazards)
	if conf.Int() != 255-int64(core.DefaultPenalties[3]) || hz.Str() != "corrupted" {
		t.Errorf("confidence %d hazards %q", conf.Int(), hz.Str())
	}
}

func TestCounterWrapIsOverflow(t *testing.T) {
	next := &sink{}
	p, clk := newTestProcessor(t, next)
	md := pmetric.NewMetrics()
	m := md.ResourceMetrics().AppendEmpty().ScopeMetrics().AppendEmpty().Metrics().AppendEmpty()
	m.SetName("requests")
	sum := m.SetEmptySum()
	sum.SetIsMonotonic(true)
	for i, v := range []float64{100, 5} {
		dp := sum.DataPoints().AppendEmpty()
		dp.SetTimestamp(pcommon.NewTimestampFromTime(clk.now.Add(time.Duration(i) * time.Second)))
		dp.SetDoubleValue(v)
		clk.now = clk.now.Add(time.Second)
	}
	if err := p.ConsumeMetrics(context.Background(), md); err != nil {
		t.Fatal(err)
	}
	dps := md.ResourceMetrics().At(0).ScopeMetrics().At(0).Metrics().At(0).Sum().DataPoints()
	hz, _ := dps.At(1).Attributes().Get(AttrHazards)
	if hz.Str() != "overflowed" {
		t.Errorf("hazards %q, want overflowed", hz.Str())
	}
}

func TestStalenessFiresOnLaterBatch(t *testing.T) {
	next := &sink{}
	p, clk := newTestProcessor(t, next)
	if err := p.ConsumeMetrics(context.Background(), gaugeBatch("cpu", clk.now, 1)); err != nil {
		t.Fatal(err)
	}
	// Deadline is 3 x 10 s after arrival; a batch 40 s later with another series fires it.
	clk.now = clk.now.Add(40 * time.Second)
	if err := p.ConsumeMetrics(context.Background(), gaugeBatch("mem", clk.now, 1)); err != nil {
		t.Fatal(err)
	}
	if got := p.MissingFired(); got != 1 {
		t.Errorf("missing fired %d times, want 1", got)
	}
}

func TestOtherMetricTypesPassThrough(t *testing.T) {
	next := &sink{}
	p, clk := newTestProcessor(t, next)
	md := pmetric.NewMetrics()
	m := md.ResourceMetrics().AppendEmpty().ScopeMetrics().AppendEmpty().Metrics().AppendEmpty()
	m.SetName("latency")
	h := m.SetEmptyHistogram().DataPoints().AppendEmpty()
	h.SetTimestamp(pcommon.NewTimestampFromTime(clk.now))
	h.SetCount(3)
	if err := p.ConsumeMetrics(context.Background(), md); err != nil {
		t.Fatal(err)
	}
	if h.Attributes().Len() != 0 {
		t.Error("histogram point was annotated")
	}
}

func TestOverCapIsUnchecked(t *testing.T) {
	next := &sink{}
	set := processor.Settings{ID: component.MustNewID(TypeStr), TelemetrySettings: component.TelemetrySettings{Logger: zap.NewNop()}}
	cfg := DefaultConfig()
	cfg.MaxSeries = 1
	p, err := newMetricsProcessor(set, cfg, next)
	if err != nil {
		t.Fatal(err)
	}
	clk := &fakeClock{now: time.Unix(1_000, 0)}
	p.clock = clk.read
	if err := p.ConsumeMetrics(context.Background(), gaugeBatch("a", clk.now, 1, 2)); err != nil {
		t.Fatal(err)
	}
	if err := p.ConsumeMetrics(context.Background(), gaugeBatch("b", clk.now, 3)); err != nil {
		t.Fatal(err)
	}
	conf, _ := dataPoints(next.batches[1])[0].Attributes().Get(AttrHazards)
	if conf.Str() != "unchecked" {
		t.Errorf("over-cap hazards %q", conf.Str())
	}
}

func TestConfigValidation(t *testing.T) {
	if err := DefaultConfig().Validate(); err != nil {
		t.Fatal(err)
	}
	bad := DefaultConfig()
	bad.MaxSeries = 0
	if bad.Validate() == nil {
		t.Error("max_series 0 accepted")
	}
	bad = DefaultConfig()
	bad.ExpectedInterval = 0
	if bad.Validate() == nil {
		t.Error("expected_interval 0 accepted")
	}
}

func TestFactoryCreatesMetricsProcessor(t *testing.T) {
	f := NewFactory()
	if f.Type().String() != TypeStr {
		t.Fatalf("type %s", f.Type())
	}
	set := processor.Settings{ID: component.MustNewID(TypeStr), TelemetrySettings: component.TelemetrySettings{Logger: zap.NewNop()}}
	mp, err := f.CreateMetrics(context.Background(), set, f.CreateDefaultConfig(), &sink{})
	if err != nil {
		t.Fatal(err)
	}
	if err := mp.Start(context.Background(), nil); err != nil {
		t.Fatal(err)
	}
	if !mp.Capabilities().MutatesData {
		t.Error("processor must declare MutatesData")
	}
}
