package processor

import (
	"context"
	"encoding/hex"
	"testing"
	"time"

	core "plausibility/core"

	"go.opentelemetry.io/collector/component"
	"go.opentelemetry.io/collector/consumer"
	"go.opentelemetry.io/collector/pdata/pcommon"
	"go.opentelemetry.io/collector/pdata/pmetric"
	"go.opentelemetry.io/collector/processor"
	"go.uber.org/zap"
)

// captureSink is a downstream consumer that keeps every batch it receives.
type captureSink struct{ batches []pmetric.Metrics }

func (c *captureSink) Capabilities() consumer.Capabilities { return consumer.Capabilities{} }

func (c *captureSink) ConsumeMetrics(_ context.Context, md pmetric.Metrics) error {
	c.batches = append(c.batches, md)
	return nil
}

const sec = int64(time.Second)

// gaugeBatch builds one batch with one gauge `name` carrying the given (timestamp, value) points.
func gaugeBatch(name string, points ...[2]float64) pmetric.Metrics {
	md := pmetric.NewMetrics()
	rm := md.ResourceMetrics().AppendEmpty()
	rm.Resource().Attributes().PutStr("service.name", "payment")
	sm := rm.ScopeMetrics().AppendEmpty()
	sm.Scope().SetName("test")
	m := sm.Metrics().AppendEmpty()
	m.SetName(name)
	dps := m.SetEmptyGauge().DataPoints()
	for _, p := range points {
		dp := dps.AppendEmpty()
		dp.SetTimestamp(pcommon.Timestamp(int64(p[0] * float64(sec))))
		dp.SetDoubleValue(p[1])
	}
	return md
}

func newTestProcessor(t *testing.T, cfg *Config, next consumer.Metrics) *metricsProcessor {
	t.Helper()
	set := processor.Settings{}
	set.Logger = zap.NewNop()
	p, err := newMetricsProcessor(set, cfg, next)
	if err != nil {
		t.Fatal(err)
	}
	return p
}

// dpAttrs returns the attributes of the datapoint at index i of the first metric of the batch.
func dpAttrs(t *testing.T, md pmetric.Metrics, i int) pcommon.Map {
	t.Helper()
	m := md.ResourceMetrics().At(0).ScopeMetrics().At(0).Metrics().At(0)
	return m.Gauge().DataPoints().At(i).Attributes()
}

func intAttr(t *testing.T, m pcommon.Map, key string) int64 {
	t.Helper()
	v, ok := m.Get(key)
	if !ok {
		t.Fatalf("missing attribute %s", key)
	}
	return v.Int()
}

func strAttr(t *testing.T, m pcommon.Map, key string) string {
	t.Helper()
	v, ok := m.Get(key)
	if !ok {
		t.Fatalf("missing attribute %s", key)
	}
	return v.Str()
}

// Every datapoint carries the full verdict, and its wire attribute is the 16-byte verdict.
func TestVerdictAttributesOnEveryDatapoint(t *testing.T) {
	sink := &captureSink{}
	p := newTestProcessor(t, DefaultConfig(), sink)
	p.clock = func() time.Time { return time.Unix(0, 10*sec) }

	md := gaugeBatch("throughput", [2]float64{1, 100}, [2]float64{2, 101}, [2]float64{3, 102})
	if err := p.ConsumeMetrics(context.Background(), md); err != nil {
		t.Fatal(err)
	}
	if len(sink.batches) != 1 {
		t.Fatalf("forwarded %d batches", len(sink.batches))
	}
	for i := 0; i < 3; i++ {
		a := dpAttrs(t, sink.batches[0], i)
		wire := strAttr(t, a, AttrWire)
		b, err := hex.DecodeString(wire)
		if err != nil || len(b) != 16 {
			t.Fatalf("datapoint %d: wire %q", i, wire)
		}
		var raw [16]byte
		copy(raw[:], b)
		v := core.VerdictFromBytes(raw)
		if int64(v.Confidence) != intAttr(t, a, AttrConfidence) ||
			int64(v.Flags) != intAttr(t, a, AttrFlags) ||
			int64(v.Action) != intAttr(t, a, AttrAction) ||
			int64(v.ThresholdVersion) != intAttr(t, a, AttrThresholdVersion) {
			t.Fatalf("datapoint %d: attributes disagree with the wire verdict %+v", i, v)
		}
		if v.FormatVersion != core.FormatVersion {
			t.Fatalf("format version %d", v.FormatVersion)
		}
	}
}

// Without a published cold table the cold results are not valid, so UNCHECKED is set (SPEC 6).
func TestUncheckedWithoutColdResults(t *testing.T) {
	sink := &captureSink{}
	p := newTestProcessor(t, DefaultConfig(), sink)
	p.clock = func() time.Time { return time.Unix(0, sec) }
	if err := p.ConsumeMetrics(context.Background(), gaugeBatch("x", [2]float64{1, 1})); err != nil {
		t.Fatal(err)
	}
	a := dpAttrs(t, sink.batches[0], 0)
	if strAttr(t, a, AttrHazards) != "UNCHECKED" {
		t.Fatalf("hazards %q", strAttr(t, a, AttrHazards))
	}
}

// A non-finite value is CORRUPT and is annotated, not dropped.
func TestCorruptValueIsAnnotated(t *testing.T) {
	sink := &captureSink{}
	p := newTestProcessor(t, DefaultConfig(), sink)
	p.clock = func() time.Time { return time.Unix(0, 3*sec) }
	md := gaugeBatch("x", [2]float64{1, 1}, [2]float64{2, 0})
	md.ResourceMetrics().At(0).ScopeMetrics().At(0).Metrics().At(0).Gauge().DataPoints().At(1).SetDoubleValue(0)
	// Replace the second value with NaN through the value type.
	dp := md.ResourceMetrics().At(0).ScopeMetrics().At(0).Metrics().At(0).Gauge().DataPoints().At(1)
	dp.SetDoubleValue(nan())
	if err := p.ConsumeMetrics(context.Background(), md); err != nil {
		t.Fatal(err)
	}
	a := dpAttrs(t, sink.batches[0], 1)
	if strAttr(t, a, AttrHazards) != "CORRUPT,UNCHECKED" {
		t.Fatalf("hazards %q", strAttr(t, a, AttrHazards))
	}
}

// A burst of identical values in one batch is deduplicated: the datapoints share one run verdict.
func TestRunVerdictCoversAbsorbedDatapoints(t *testing.T) {
	cfg := DefaultConfig()
	cfg.Budget = 2
	cfg.Window = time.Second
	sink := &captureSink{}
	p := newTestProcessor(t, cfg, sink)
	p.clock = func() time.Time { return time.Unix(0, 100*sec) }
	var points [][2]float64
	for i := 0; i < 8; i++ {
		points = append(points, [2]float64{float64(i) * 0.01, 5})
	}
	// All within one window, so the count climbs past the budget and the run is formed.
	if err := p.ConsumeMetrics(context.Background(), gaugeBatch("rapid", points...)); err != nil {
		t.Fatal(err)
	}
	md := sink.batches[0]
	var kinds []string
	for i := 0; i < 8; i++ {
		a := dpAttrs(t, md, i)
		if strAttr(t, a, AttrHazards) == "" {
			t.Fatalf("datapoint %d has no hazard", i)
		}
		kinds = append(kinds, strAttr(t, a, AttrKind))
	}
	if kinds[len(kinds)-1] == "" {
		t.Fatal("last datapoint has no record kind")
	}
	// Datapoints absorbed by one run carry the same verdict bytes as that run.
	last := strAttr(t, dpAttrs(t, md, 7), AttrWire)
	seen := false
	for i := 0; i < 8; i++ {
		if strAttr(t, dpAttrs(t, md, i), AttrWire) == last {
			seen = true
		}
	}
	if !seen {
		t.Fatal("no datapoint shares the record's verdict")
	}
}

// A series that goes silent produces a MISSING datapoint, timed at its staleness deadline.
func TestMissingBecomesDatapointOfMissingMetric(t *testing.T) {
	cfg := DefaultConfig()
	cfg.ExpectedInterval = time.Second
	cfg.StaleFactor = 3
	sink := &captureSink{}
	p := newTestProcessor(t, cfg, sink)
	p.clock = func() time.Time { return time.Unix(0, 1*sec) }
	if err := p.ConsumeMetrics(context.Background(), gaugeBatch("payment", [2]float64{1, 7})); err != nil {
		t.Fatal(err)
	}
	// A later batch for another series moves stream time past the deadline (1s + 3s = 4s).
	p.clock = func() time.Time { return time.Unix(0, 10*sec) }
	if err := p.ConsumeMetrics(context.Background(), gaugeBatch("other", [2]float64{10, 1})); err != nil {
		t.Fatal(err)
	}
	md := sink.batches[1]
	var found bool
	rms := md.ResourceMetrics()
	for i := 0; i < rms.Len(); i++ {
		sms := rms.At(i).ScopeMetrics()
		for j := 0; j < sms.Len(); j++ {
			ms := sms.At(j).Metrics()
			for k := 0; k < ms.Len(); k++ {
				m := ms.At(k)
				if m.Name() != MissingMetric {
					continue
				}
				dp := m.Gauge().DataPoints().At(0)
				if dp.Timestamp() != pcommon.Timestamp(4*sec) {
					t.Fatalf("missing at %d, want the deadline 4s", dp.Timestamp())
				}
				if strAttr(t, dp.Attributes(), "plausibility.metric") != "payment" {
					t.Fatal("missing datapoint does not name its metric")
				}
				if strAttr(t, dp.Attributes(), AttrHazards) != "MISSING,UNCHECKED" {
					t.Fatalf("hazards %q", strAttr(t, dp.Attributes(), AttrHazards))
				}
				found = true
			}
		}
	}
	if !found {
		t.Fatal("no MISSING datapoint emitted")
	}
}

// Histograms are not checked and pass through with no verdict attributes.
func TestNonNumericMetricsPassUnchecked(t *testing.T) {
	sink := &captureSink{}
	p := newTestProcessor(t, DefaultConfig(), sink)
	md := pmetric.NewMetrics()
	m := md.ResourceMetrics().AppendEmpty().ScopeMetrics().AppendEmpty().Metrics().AppendEmpty()
	m.SetName("latency")
	m.SetEmptyHistogram().DataPoints().AppendEmpty().SetCount(3)
	if err := p.ConsumeMetrics(context.Background(), md); err != nil {
		t.Fatal(err)
	}
	if _, ok := sink.batches[0].ResourceMetrics().At(0).ScopeMetrics().At(0).Metrics().At(0).Histogram().DataPoints().At(0).Attributes().Get(AttrWire); ok {
		t.Fatal("histogram datapoint got a verdict")
	}
}

// The series identity depends on the attributes, not on their insertion order.
func TestSeriesIDIsStableAndOrderFree(t *testing.T) {
	res := pcommon.NewMap()
	res.PutStr("a", "1")
	res.PutStr("b", "2")
	res2 := pcommon.NewMap()
	res2.PutStr("b", "2")
	res2.PutStr("a", "1")
	dp := pcommon.NewMap()
	id1 := seriesID(res, "s", "m", dp)
	if id1 != seriesID(res2, "s", "m", dp) {
		t.Fatal("identity depends on attribute order")
	}
	if id1 == seriesID(res, "s", "other", dp) {
		t.Fatal("different metrics share an identity")
	}
}

func TestFactoryCreatesAProcessor(t *testing.T) {
	f := NewFactory()
	if f.Type().String() != TypeName {
		t.Fatalf("type %s", f.Type())
	}
	cfg := f.CreateDefaultConfig()
	if err := cfg.(*Config).Validate(); err != nil {
		t.Fatalf("default config invalid: %v", err)
	}
	set := processor.Settings{ID: component.NewID(f.Type())}
	set.Logger = zap.NewNop()
	p, err := f.CreateMetrics(context.Background(), set, cfg, &captureSink{})
	if err != nil {
		t.Fatal(err)
	}
	if err := p.Start(context.Background(), nil); err != nil {
		t.Fatal(err)
	}
	if err := p.ConsumeMetrics(context.Background(), gaugeBatch("x", [2]float64{1, 1})); err != nil {
		t.Fatal(err)
	}
}

func TestConfigValidation(t *testing.T) {
	bad := DefaultConfig()
	bad.ExpectedInterval = 0
	if err := bad.Validate(); err == nil {
		t.Fatal("zero expected interval accepted")
	}
	bad = DefaultConfig()
	bad.MaxSeries = 0
	if err := bad.Validate(); err == nil {
		t.Fatal("zero max_series accepted")
	}
	bad = DefaultConfig()
	lo, hi := 2.0, 1.0
	bad.Min, bad.Max = &lo, &hi
	if err := bad.Validate(); err == nil {
		t.Fatal("min above max accepted")
	}
}

func nan() float64 {
	var z float64
	return z / z
}
