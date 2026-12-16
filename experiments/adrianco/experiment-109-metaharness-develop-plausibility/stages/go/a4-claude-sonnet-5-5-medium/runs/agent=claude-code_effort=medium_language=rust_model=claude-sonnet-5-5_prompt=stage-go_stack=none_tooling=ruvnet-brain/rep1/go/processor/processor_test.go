package plausibility

import (
	"context"
	"testing"
	"time"

	"go.opentelemetry.io/collector/consumer/consumertest"
	"go.opentelemetry.io/collector/pdata/pcommon"
	"go.opentelemetry.io/collector/pdata/pmetric"
	"go.opentelemetry.io/collector/processor/processortest"

	"github.com/plausibility/plausibility/go/core"
)

type clock struct{ t time.Time }

func (c *clock) now() time.Time { return c.t }

func newTest(t *testing.T, cfg *Config) (*processorImpl, *consumertest.MetricsSink, *clock) {
	t.Helper()
	sink := new(consumertest.MetricsSink)
	clk := &clock{t: time.Unix(1_700_000_000, 0)}
	p, err := newProcessor(cfg, sink, clk.now)
	if err != nil {
		t.Fatal(err)
	}
	return p, sink, clk
}

func testConfig() *Config {
	c := defaultConfig().(*Config)
	c.TickInterval = 0
	f := 0.0
	c.Series = []SeriesRule{{Metric: "reqs", Kind: "counter", ExpectedInterval: time.Second, Min: &f}}
	return c
}

func batch(name string, monotonic bool, ts time.Time, vals ...float64) pmetric.Metrics {
	md := pmetric.NewMetrics()
	rm := md.ResourceMetrics().AppendEmpty()
	rm.Resource().Attributes().PutStr("service.name", "api")
	m := rm.ScopeMetrics().AppendEmpty().Metrics().AppendEmpty()
	m.SetName(name)
	s := m.SetEmptySum()
	s.SetIsMonotonic(monotonic)
	for _, v := range vals {
		dp := s.DataPoints().AppendEmpty()
		dp.SetDoubleValue(v)
		dp.SetTimestamp(pcommon.NewTimestampFromTime(ts))
		dp.Attributes().PutStr("zone", "a")
	}
	return md
}

func points(t *testing.T, sink *consumertest.MetricsSink) []pmetric.NumberDataPoint {
	t.Helper()
	var out []pmetric.NumberDataPoint
	for _, md := range sink.AllMetrics() {
		for i := 0; i < md.ResourceMetrics().Len(); i++ {
			sms := md.ResourceMetrics().At(i).ScopeMetrics()
			for j := 0; j < sms.Len(); j++ {
				ms := sms.At(j).Metrics()
				for k := 0; k < ms.Len(); k++ {
					dps := ms.At(k).Sum().DataPoints()
					for l := 0; l < dps.Len(); l++ {
						out = append(out, dps.At(l))
					}
				}
			}
		}
	}
	return out
}

func attrInt(t *testing.T, dp pmetric.NumberDataPoint, k string) int64 {
	t.Helper()
	v, ok := dp.Attributes().Get(k)
	if !ok {
		t.Fatalf("missing attribute %s", k)
	}
	return v.Int()
}

func attrStr(t *testing.T, dp pmetric.NumberDataPoint, k string) string {
	t.Helper()
	v, ok := dp.Attributes().Get(k)
	if !ok {
		t.Fatalf("missing attribute %s", k)
	}
	return v.Str()
}

func TestCleanPointGetsPassVerdict(t *testing.T) {
	p, sink, clk := newTest(t, testConfig())
	if err := p.ConsumeMetrics(context.Background(), batch("reqs", true, clk.t, 10)); err != nil {
		t.Fatal(err)
	}
	pts := points(t, sink)
	if len(pts) != 1 {
		t.Fatalf("%d points", len(pts))
	}
	dp := pts[0]
	if attrInt(t, dp, AttrConfidence) != 255 || attrStr(t, dp, AttrAction) != "pass" ||
		attrStr(t, dp, AttrRung) != "pass" || attrInt(t, dp, AttrFlags) != 0 || attrStr(t, dp, AttrRecord) != "sample" {
		t.Fatalf("attrs %v", dp.Attributes().AsRaw())
	}
	if dp.DoubleValue() != 10 {
		t.Fatal("value changed")
	}
	raw, _ := dp.Attributes().Get(AttrVerdict)
	var wire [16]byte
	copy(wire[:], raw.Bytes().AsRaw())
	v, err := core.VerdictFromBytes(wire)
	if err != nil || v.Confidence != 255 || v.ThresholdVersion != 1 {
		t.Fatalf("wire verdict %+v %v", v, err)
	}
}

func TestHazardsBecomeAttributes(t *testing.T) {
	p, sink, clk := newTest(t, testConfig())
	ctx := context.Background()
	_ = p.ConsumeMetrics(ctx, batch("reqs", true, clk.t, 10))
	ev := clk.t.Add(time.Second)
	clk.t = clk.t.Add(6 * time.Second)
	// counter decrease, and the point arrives 5 s after its event time
	_ = p.ConsumeMetrics(ctx, batch("reqs", true, ev, 3))
	pts := points(t, sink)
	if len(pts) != 2 {
		t.Fatalf("%d points", len(pts))
	}
	dp := pts[1]
	want := int64(core.FlagOverflow | core.FlagDelayed)
	if attrInt(t, dp, AttrFlags) != want || attrStr(t, dp, AttrAction) != "annotate" ||
		attrInt(t, dp, AttrLagMs) != 5000 || attrInt(t, dp, AttrConfidence) != 0 {
		t.Fatalf("attrs %v", dp.Attributes().AsRaw())
	}
	hz, _ := dp.Attributes().Get(AttrHazards)
	got := map[string]bool{}
	for i := 0; i < hz.Slice().Len(); i++ {
		got[hz.Slice().At(i).Str()] = true
	}
	if !got["overflow"] || !got["delayed"] || len(got) != 2 {
		t.Fatalf("hazards %v", got)
	}
}

// The processor must give exactly the verdict the core gives for the same input.
func TestVerdictsMatchCore(t *testing.T) {
	cfg := testConfig()
	p, sink, clk := newTest(t, cfg)
	ref := core.NewFilter(core.DefaultTable(), cfg.MaxSeries)
	sc := core.DefaultSeriesConfig()
	sc.Kind, sc.ExpectedIntervalNs, sc.Min = core.KindCounter, 1e9, 0
	id := p.seriesID(pcommon.NewResource(), "x", pcommon.NewMap())
	_ = id
	vals := []float64{1, 2, 2, 1, 5, -1}
	var want []core.Verdict
	for i, v := range vals {
		ts := clk.t.Add(time.Duration(i) * time.Second)
		clk.t = ts
		md := batch("reqs", true, ts, v)
		_ = p.ConsumeMetrics(context.Background(), md)
		rid := p.seriesID(md.ResourceMetrics().At(0).Resource(), "reqs", func() pcommon.Map {
			m := pcommon.NewMap()
			m.PutStr("zone", "a")
			return m
		}())
		if i == 0 {
			ref.Register(rid, sc)
		}
		ref.Observe(&core.Sample{Series: rid, EventNs: ts.UnixNano(), ArrivalNs: ts.UnixNano(), Value: v},
			func(r *core.Record) { want = append(want, r.Verdict) })
	}
	pts := points(t, sink)
	if len(pts) != len(want) {
		t.Fatalf("%d points, %d verdicts", len(pts), len(want))
	}
	for i, dp := range pts {
		raw, _ := dp.Attributes().Get(AttrVerdict)
		var wire [16]byte
		copy(wire[:], raw.Bytes().AsRaw())
		if wire != want[i].Bytes() {
			t.Errorf("point %d: verdict %x, core %x", i, wire, want[i].Bytes())
		}
	}
}

func TestBurstIsSummarisedAndAccounted(t *testing.T) {
	cfg := testConfig()
	cfg.Series[0].Budget = 5
	p, sink, clk := newTest(t, cfg)
	ctx := context.Background()
	const n = 400
	for i := 0; i < n; i++ { // one window: the ladder climbs to `sample`
		_ = p.ConsumeMetrics(ctx, batch("reqs", true, clk.t, 7, 7))
	}
	clk.t = clk.t.Add(5 * time.Second)
	_ = p.ConsumeMetrics(ctx, batch("reqs", true, clk.t, 8)) // new window closes aggregates
	if err := p.Shutdown(ctx); err != nil {
		t.Fatal(err)
	}
	var accounted int64
	rungs := map[string]bool{}
	for _, dp := range points(t, sink) {
		accounted += 1 + attrInt(t, dp, AttrSuppressed)
		rungs[attrStr(t, dp, AttrRung)] = true
		if attrInt(t, dp, AttrSuppressed) > 0 && attrInt(t, dp, AttrFlags)&int64(core.FlagSummarised) == 0 {
			t.Fatal("suppressed without SUMMARISED")
		}
	}
	if accounted != 2*n+1 {
		t.Fatalf("accounted %d of %d", accounted, 2*n+1)
	}
	for _, r := range []string{"pass", "dedup", "summarise", "sample"} {
		if !rungs[r] {
			t.Errorf("rung %s not seen", r)
		}
	}
}

func TestMissingEmitsStalenessMarker(t *testing.T) {
	p, sink, clk := newTest(t, testConfig())
	ctx := context.Background()
	_ = p.ConsumeMetrics(ctx, batch("reqs", true, clk.t, 1))
	clk.t = clk.t.Add(10 * time.Second) // well past 3 x 1 s
	p.emitTick(ctx)
	pts := points(t, sink)
	if len(pts) != 2 {
		t.Fatalf("%d points", len(pts))
	}
	m := pts[1]
	if attrStr(t, m, AttrRecord) != "missing" || attrInt(t, m, AttrConfidence) != 0 ||
		attrInt(t, m, AttrFlags) != int64(core.FlagMissing) || !m.Flags().NoRecordedValue() {
		t.Fatalf("attrs %v", m.Attributes().AsRaw())
	}
	if z, _ := m.Attributes().Get("zone"); z.Str() != "a" {
		t.Fatal("series attributes not preserved")
	}
	p.emitTick(ctx) // fires once per gap
	if len(points(t, sink)) != 2 {
		t.Fatal("missing fired twice")
	}
}

func TestCardinalityCapPassesUnchecked(t *testing.T) {
	cfg := testConfig()
	cfg.MaxSeries = 1
	p, sink, clk := newTest(t, cfg)
	md := batch("reqs", true, clk.t, 1)
	m2 := md.ResourceMetrics().At(0).ScopeMetrics().At(0).Metrics().AppendEmpty()
	m2.SetName("other")
	dp := m2.SetEmptyGauge().DataPoints().AppendEmpty()
	dp.SetDoubleValue(1)
	_ = p.ConsumeMetrics(context.Background(), md)
	// gauge points are not read by the Sum-only helper, so inspect directly
	g := sink.AllMetrics()[0].ResourceMetrics().At(0).ScopeMetrics().At(0).Metrics().At(1).Gauge().DataPoints().At(0)
	if attrInt(t, g, AttrFlags) != int64(core.FlagUnchecked) || attrStr(t, g, AttrAction) != "annotate" {
		t.Fatalf("attrs %v", g.Attributes().AsRaw())
	}
}

func TestFactoryAndConfig(t *testing.T) {
	f := NewFactory()
	if f.Type() != Type {
		t.Fatal("type")
	}
	cfg := f.CreateDefaultConfig().(*Config)
	if err := cfg.Validate(); err != nil {
		t.Fatal(err)
	}
	next := new(consumertest.MetricsSink)
	proc, err := f.CreateMetrics(context.Background(), processortest.NewNopSettings(Type), cfg, next)
	if err != nil || proc == nil {
		t.Fatal(err)
	}
	if !proc.Capabilities().MutatesData {
		t.Fatal("must declare mutation")
	}
	bad := *cfg
	bad.ColdMode = "sometimes"
	if bad.Validate() == nil {
		t.Fatal("bad cold_mode accepted")
	}
	bad = *cfg
	bad.MaxSeries = 0
	if bad.Validate() == nil {
		t.Fatal("max_series 0 accepted")
	}
}

func TestStartStopTimer(t *testing.T) {
	cfg := testConfig()
	cfg.TickInterval = 10 * time.Millisecond
	sink := new(consumertest.MetricsSink)
	p, _ := newProcessor(cfg, sink, nil)
	if err := p.Start(context.Background(), nil); err != nil {
		t.Fatal(err)
	}
	time.Sleep(30 * time.Millisecond)
	if err := p.Shutdown(context.Background()); err != nil {
		t.Fatal(err)
	}
}
