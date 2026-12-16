package processor

import (
	"context"
	"testing"
	"time"

	"go.opentelemetry.io/collector/component"
	"go.opentelemetry.io/collector/consumer/consumertest"
	"go.opentelemetry.io/collector/pdata/pcommon"
	"go.opentelemetry.io/collector/pdata/pmetric"
	"go.opentelemetry.io/collector/processor/processortest"
)

const sec = time.Second

type point struct {
	event time.Duration // event time since the epoch
	value float64
}

// gaugeMD builds one gauge metric with the given data points.
func gaugeMD(name string, pts ...point) pmetric.Metrics {
	md := pmetric.NewMetrics()
	m := md.ResourceMetrics().AppendEmpty().ScopeMetrics().AppendEmpty().Metrics().AppendEmpty()
	m.SetName(name)
	g := m.SetEmptyGauge()
	for _, p := range pts {
		dp := g.DataPoints().AppendEmpty()
		dp.SetTimestamp(pcommon.Timestamp(p.event))
		dp.SetDoubleValue(p.value)
	}
	return md
}

// sumMD builds one sum metric.
func sumMD(name string, temporality pmetric.AggregationTemporality, monotonic bool, pts ...point) pmetric.Metrics {
	md := pmetric.NewMetrics()
	m := md.ResourceMetrics().AppendEmpty().ScopeMetrics().AppendEmpty().Metrics().AppendEmpty()
	m.SetName(name)
	s := m.SetEmptySum()
	s.SetAggregationTemporality(temporality)
	s.SetIsMonotonic(monotonic)
	for _, p := range pts {
		dp := s.DataPoints().AppendEmpty()
		dp.SetTimestamp(pcommon.Timestamp(p.event))
		dp.SetDoubleValue(p.value)
	}
	return md
}

type harness struct {
	t    *testing.T
	p    *plausibilityProcessor
	sink *consumertest.MetricsSink
	at   time.Time // arrival time used for every batch
}

func newHarness(t *testing.T, mut func(*Config)) *harness {
	t.Helper()
	f := NewFactory()
	cfg := f.CreateDefaultConfig().(*Config)
	if mut != nil {
		mut(cfg)
	}
	sink := new(consumertest.MetricsSink)
	m, err := f.CreateMetrics(context.Background(), processortest.NewNopSettings(component.MustNewType(TypeStr)), cfg, sink)
	if err != nil {
		t.Fatal(err)
	}
	h := &harness{t: t, p: m.(*plausibilityProcessor), sink: sink, at: time.Unix(1000, 0)}
	h.p.now = func() time.Time { return h.at }
	return h
}

func (h *harness) consume(md pmetric.Metrics) {
	h.t.Helper()
	if err := h.p.ConsumeMetrics(context.Background(), md); err != nil {
		h.t.Fatal(err)
	}
}

// dataPoints returns every data point delivered downstream, with its metric name.
type delivered struct {
	name   string
	metric pmetric.Metric
	dp     pmetric.NumberDataPoint
}

func (h *harness) delivered() []delivered {
	var out []delivered
	for _, md := range h.sink.AllMetrics() {
		rms := md.ResourceMetrics()
		for i := 0; i < rms.Len(); i++ {
			sms := rms.At(i).ScopeMetrics()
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
						out = append(out, delivered{name: m.Name(), metric: m})
						continue
					}
					for d := 0; d < dps.Len(); d++ {
						out = append(out, delivered{name: m.Name(), metric: m, dp: dps.At(d)})
					}
				}
			}
		}
	}
	return out
}

func attrInt(t *testing.T, dp pmetric.NumberDataPoint, key string) int64 {
	t.Helper()
	v, ok := dp.Attributes().Get(key)
	if !ok {
		t.Fatalf("data point has no attribute %s", key)
	}
	return v.Int()
}

func attrStr(t *testing.T, dp pmetric.NumberDataPoint, key string) string {
	t.Helper()
	v, ok := dp.Attributes().Get(key)
	if !ok {
		t.Fatalf("data point has no attribute %s", key)
	}
	return v.Str()
}

func TestCleanGaugeCarriesVerdictAttributes(t *testing.T) {
	h := newHarness(t, nil)
	h.at = time.Unix(1000, 0)
	// event times one second apart, arriving 20 ms later
	pts := []point{}
	for k := 0; k < 3; k++ {
		pts = append(pts, point{event: 999900*time.Millisecond + time.Duration(k)*500*time.Millisecond, value: 5})
	}
	h.consume(gaugeMD("temp", pts...))

	got := h.delivered()
	if len(got) != 3 {
		t.Fatalf("delivered %d data points, want 3", len(got))
	}
	for _, d := range got {
		if d.name != "temp" || d.dp.DoubleValue() != 5 {
			t.Fatalf("unexpected data point %s=%v", d.name, d.dp.DoubleValue())
		}
		if attrInt(t, d.dp, AttrConfidence) != 255 || attrInt(t, d.dp, AttrFlags) != 0 ||
			attrStr(t, d.dp, AttrAction) != "pass" || attrStr(t, d.dp, AttrRung) != "pass" ||
			attrInt(t, d.dp, AttrThresholdVersion) != 1 || attrInt(t, d.dp, AttrSuppressed) != 0 {
			t.Fatalf("unexpected verdict attributes on clean point")
		}
	}
}

func TestCorruptedValueIsFlaggedAsAttributes(t *testing.T) {
	h := newHarness(t, nil)
	h.consume(gaugeMD("temp", point{event: 999900 * time.Millisecond, value: 5}))
	h.consume(gaugeMD("temp", point{event: 1000900 * time.Millisecond, value: nan()}))
	got := h.delivered()
	last := got[len(got)-1].dp
	// NaN sets CORRUPTED (bit 3, value 8), penalty 192, so confidence 63
	if attrInt(t, last, AttrFlags) != 8 || attrInt(t, last, AttrConfidence) != 63 ||
		attrStr(t, last, AttrAction) != "annotate" {
		t.Fatalf("NaN not annotated as CORRUPTED: flags=%d confidence=%d action=%s",
			attrInt(t, last, AttrFlags), attrInt(t, last, AttrConfidence), attrStr(t, last, AttrAction))
	}
}

func TestCumulativeMonotonicSumIsACounter(t *testing.T) {
	h := newHarness(t, nil)
	h.consume(sumMD("requests", pmetric.AggregationTemporalityCumulative, true,
		point{event: 999900 * time.Millisecond, value: 10}, point{event: 1000900 * time.Millisecond, value: 5}))
	got := h.delivered()
	if attrInt(t, got[1].dp, AttrFlags)&0x4 == 0 {
		t.Fatal("decreasing cumulative counter not OVERFLOW")
	}
}

func TestDeltaSumIsJudgedAsAGauge(t *testing.T) {
	h := newHarness(t, nil)
	h.consume(sumMD("requests", pmetric.AggregationTemporalityDelta, true,
		point{event: 999900 * time.Millisecond, value: 10}, point{event: 1000900 * time.Millisecond, value: 5}))
	for _, d := range h.delivered() {
		if attrInt(t, d.dp, AttrFlags)&0x4 != 0 {
			t.Fatal("a delta sum that falls was flagged as a counter wrap")
		}
	}
}

func TestMissingSeriesFiresOnTickAsValuelessPoint(t *testing.T) {
	h := newHarness(t, func(c *Config) { c.ExpectedInterval = sec })
	h.consume(gaugeMD("temp", point{event: 999900 * time.Millisecond, value: 5}))
	h.sink.Reset()
	// deadline is arrival + 3 s; tick well after it
	h.p.tick(h.at.Add(10 * sec))
	got := h.delivered()
	if len(got) != 1 {
		t.Fatalf("delivered %d data points on tick, want 1", len(got))
	}
	dp := got[0].dp
	if dp.ValueType() != pmetric.NumberDataPointValueTypeEmpty {
		t.Fatal("missing record carries a value")
	}
	if attrInt(t, dp, AttrFlags) != 1 || attrInt(t, dp, AttrConfidence) != 0 {
		t.Fatalf("missing verdict wrong: flags=%d confidence=%d", attrInt(t, dp, AttrFlags), attrInt(t, dp, AttrConfidence))
	}
}

func TestRunsAreSummarisedAndFlushedOnShutdown(t *testing.T) {
	h := newHarness(t, nil)
	var pts []point
	for k := 0; k < 200; k++ {
		pts = append(pts, point{event: time.Duration(999500)*time.Millisecond + time.Duration(k)*4*time.Millisecond, value: 7})
	}
	h.consume(gaugeMD("temp", pts...))
	if err := h.p.Shutdown(context.Background()); err != nil {
		t.Fatal(err)
	}
	var accounted int64
	for _, d := range h.delivered() {
		accounted += 1 + attrInt(t, d.dp, AttrSuppressed)
	}
	if accounted != 200 {
		t.Fatalf("accounted %d samples from 200 identical points", accounted)
	}
	if n := h.sink.DataPointCount(); n >= 200 {
		t.Fatalf("ladder did not reduce volume: %d data points", n)
	}
}

func TestSeriesCapFailsOpen(t *testing.T) {
	h := newHarness(t, func(c *Config) { c.MaxSeries = 1 })
	h.consume(gaugeMD("a", point{event: 999900 * time.Millisecond, value: 1}))
	h.consume(gaugeMD("b", point{event: 999900 * time.Millisecond, value: 1}))
	got := h.delivered()
	if len(got) != 2 {
		t.Fatalf("delivered %d, want 2", len(got))
	}
	if attrInt(t, got[1].dp, AttrFlags) != 1<<10 {
		t.Fatalf("series over the cap not UNCHECKED: flags %d", attrInt(t, got[1].dp, AttrFlags))
	}
}

func TestStaleMarkersAndOtherTypesPassThroughUnchanged(t *testing.T) {
	h := newHarness(t, nil)
	md := pmetric.NewMetrics()
	sm := md.ResourceMetrics().AppendEmpty().ScopeMetrics().AppendEmpty()
	g := sm.Metrics().AppendEmpty()
	g.SetName("stale")
	dp := g.SetEmptyGauge().DataPoints().AppendEmpty()
	dp.SetTimestamp(pcommon.Timestamp(999900 * time.Millisecond))
	dp.SetFlags(dp.Flags().WithNoRecordedValue(true))
	hist := sm.Metrics().AppendEmpty()
	hist.SetName("latency")
	hist.SetEmptyHistogram()
	h.consume(md)

	seen := map[string]bool{}
	for _, d := range h.delivered() {
		seen[d.name] = true
		if d.metric.Type() != pmetric.MetricTypeGauge && d.metric.Type() != pmetric.MetricTypeSum {
			continue // non-numeric: no data points to inspect
		}
		if _, ok := d.dp.Attributes().Get(AttrFlags); ok {
			t.Fatalf("pass-through point of %s carries verdict attributes", d.name)
		}
	}
	if !seen["stale"] || !seen["latency"] {
		t.Fatalf("pass-through metrics missing: %v", seen)
	}
}

func TestConfigValidation(t *testing.T) {
	c := defaultConfig()
	if err := c.Validate(); err != nil {
		t.Fatalf("defaults invalid: %v", err)
	}
	c.MaxSeries = 0
	c.TickInterval = 0
	if err := c.Validate(); err == nil {
		t.Fatal("invalid config accepted")
	}
}

func TestFactoryTypeAndStabilityAndDefaults(t *testing.T) {
	f := NewFactory()
	if f.Type().String() != TypeStr {
		t.Fatalf("type %s", f.Type())
	}
	if _, ok := f.CreateDefaultConfig().(*Config); !ok {
		t.Fatal("default config has the wrong type")
	}
	if f.MetricsStability() != component.StabilityLevelDevelopment {
		t.Fatal("stability level changed")
	}
}

// TestBackgroundTickEmitsMissing runs the real ticker goroutine (Start/Shutdown).
func TestBackgroundTickEmitsMissing(t *testing.T) {
	f := NewFactory()
	cfg := f.CreateDefaultConfig().(*Config)
	cfg.TickInterval = 5 * time.Millisecond
	cfg.ExpectedInterval = 10 * time.Millisecond
	sink := new(consumertest.MetricsSink)
	m, err := f.CreateMetrics(context.Background(), processortest.NewNopSettings(component.MustNewType(TypeStr)), cfg, sink)
	if err != nil {
		t.Fatal(err)
	}
	ctx := context.Background()
	if err := m.Start(ctx, nil); err != nil {
		t.Fatal(err)
	}
	now := time.Now()
	if err := m.ConsumeMetrics(ctx, gaugeMD("pulse", point{event: pcommonNano(now), value: 1})); err != nil {
		t.Fatal(err)
	}
	deadline := time.Now().Add(5 * time.Second)
	for sink.DataPointCount() < 2 && time.Now().Before(deadline) {
		time.Sleep(5 * time.Millisecond)
	}
	if err := m.Shutdown(ctx); err != nil {
		t.Fatal(err)
	}
	if sink.DataPointCount() < 2 {
		t.Fatalf("no missing point emitted by the background tick (have %d)", sink.DataPointCount())
	}
}

func pcommonNano(t time.Time) time.Duration { return time.Duration(t.UnixNano()) }

func nan() float64 {
	zero := 0.0
	return zero / zero
}
