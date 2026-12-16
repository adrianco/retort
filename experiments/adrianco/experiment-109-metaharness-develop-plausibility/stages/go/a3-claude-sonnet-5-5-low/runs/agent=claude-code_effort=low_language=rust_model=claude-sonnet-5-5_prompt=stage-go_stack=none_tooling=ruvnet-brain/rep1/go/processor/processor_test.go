package plausibility

import (
	"context"
	"math"
	"math/rand"
	"testing"
	"time"

	"go.opentelemetry.io/collector/component"
	"go.opentelemetry.io/collector/consumer/consumertest"
	"go.opentelemetry.io/collector/pdata/pcommon"
	"go.opentelemetry.io/collector/pdata/pmetric"
	"go.opentelemetry.io/collector/processor/processortest"

	"github.com/plausibility/plausibility/go/core"
)

type fakeClock struct{ t time.Time }

func (c *fakeClock) now() time.Time { return c.t }

func newTest(t *testing.T, mut func(*Config)) (*plausibilityProcessor, *consumertest.MetricsSink, *fakeClock) {
	cfg := DefaultConfig()
	cfg.TickInterval = 0
	d := time.Second
	cfg.Defaults.ExpectedInterval = &d
	if mut != nil {
		mut(cfg)
	}
	sink := new(consumertest.MetricsSink)
	clk := &fakeClock{t: time.Unix(1000, 0)}
	p, err := newProcessor(cfg, sink, clk.now)
	if err != nil {
		t.Fatal(err)
	}
	return p, sink, clk
}

func gauge(name string, ts time.Time, vals ...float64) pmetric.Metrics {
	md := pmetric.NewMetrics()
	m := md.ResourceMetrics().AppendEmpty().ScopeMetrics().AppendEmpty().Metrics().AppendEmpty()
	m.SetName(name)
	for _, v := range vals {
		dp := m.SetEmptyGauge().DataPoints().AppendEmpty()
		dp.SetTimestamp(pcommon.NewTimestampFromTime(ts))
		dp.SetDoubleValue(v)
		dp.Attributes().PutStr("zone", "a")
	}
	return md
}

func points(md pmetric.Metrics) (out []pmetric.NumberDataPoint) {
	for i := 0; i < md.ResourceMetrics().Len(); i++ {
		sms := md.ResourceMetrics().At(i).ScopeMetrics()
		for j := 0; j < sms.Len(); j++ {
			ms := sms.At(j).Metrics()
			for k := 0; k < ms.Len(); k++ {
				dps := ms.At(k).Gauge().DataPoints()
				for l := 0; l < dps.Len(); l++ {
					out = append(out, dps.At(l))
				}
			}
		}
	}
	return
}

func attrInt(t *testing.T, dp pmetric.NumberDataPoint, k string) int64 {
	v, ok := dp.Attributes().Get(k)
	if !ok {
		t.Fatalf("missing attribute %s", k)
	}
	return v.Int()
}

func attrStr(t *testing.T, dp pmetric.NumberDataPoint, k string) string {
	v, ok := dp.Attributes().Get(k)
	if !ok {
		t.Fatalf("missing attribute %s", k)
	}
	return v.Str()
}

func TestVerdictsAsAttributes(t *testing.T) {
	p, sink, clk := newTest(t, nil)
	ctx := context.Background()
	// clean
	_ = p.ConsumeMetrics(ctx, gauge("cpu", clk.t, 5))
	// delayed (event 5 s before arrival)
	clk.t = clk.t.Add(time.Second)
	_ = p.ConsumeMetrics(ctx, gauge("cpu", clk.t.Add(-5*time.Second), 5))
	// NaN
	clk.t = clk.t.Add(time.Second)
	_ = p.ConsumeMetrics(ctx, gauge("cpu", clk.t, math.NaN()))
	all := sink.AllMetrics()
	if len(all) != 3 {
		t.Fatalf("batches %d", len(all))
	}
	d0, d1, d2 := points(all[0])[0], points(all[1])[0], points(all[2])[0]
	if attrInt(t, d0, AttrConfidence) != 255 || attrStr(t, d0, AttrAction) != "pass" || attrInt(t, d0, AttrFlags) != 0 ||
		attrStr(t, d0, AttrRung) != "pass" || attrInt(t, d0, AttrFormatVersion) != 1 {
		t.Fatalf("clean attrs %v", d0.Attributes().AsRaw())
	}
	if attrInt(t, d1, AttrConfidence) != 95 || attrStr(t, d1, AttrAction) != "annotate" ||
		attrInt(t, d1, AttrFlags) != int64(core.FlagDelayed|core.FlagOutOfOrder) || attrInt(t, d1, AttrLagMs) != 5000 {
		t.Fatalf("delayed attrs %v", d1.Attributes().AsRaw())
	}
	if attrInt(t, d2, AttrFlags)&int64(core.FlagCorrupted) == 0 {
		t.Fatalf("nan attrs %v", d2.Attributes().AsRaw())
	}
	if v, _ := d0.Attributes().Get("zone"); v.Str() != "a" {
		t.Fatal("original attributes lost")
	}
}

func TestMissingEmittedOnTick(t *testing.T) {
	p, sink, clk := newTest(t, nil)
	ctx := context.Background()
	_ = p.ConsumeMetrics(ctx, gauge("cpu", clk.t, 1))
	clk.t = clk.t.Add(2 * time.Second)
	_ = p.Tick(ctx)
	if sink.DataPointCount() != 1 {
		t.Fatal("not yet missing")
	}
	clk.t = clk.t.Add(2 * time.Second) // deadline = arrival + 3 x 1 s
	_ = p.Tick(ctx)
	_ = p.Tick(ctx) // fires once
	all := sink.AllMetrics()
	if len(all) != 2 {
		t.Fatalf("batches %d", len(all))
	}
	dp := points(all[1])[0]
	if attrStr(t, dp, AttrRecordKind) != "missing" || attrInt(t, dp, AttrConfidence) != 0 ||
		attrInt(t, dp, AttrFlags) != int64(core.FlagMissing) || !dp.Flags().NoRecordedValue() {
		t.Fatalf("missing attrs %v", dp.Attributes().AsRaw())
	}
	if all[1].ResourceMetrics().At(0).ScopeMetrics().At(0).Metrics().At(0).Name() != "cpu" {
		t.Fatal("missing record lost metric name")
	}
}

func TestSpikeLadderAbsorbsAndSummarises(t *testing.T) {
	p, sink, clk := newTest(t, func(c *Config) { c.Defaults.Budget = 4 })
	ctx := context.Background()
	const n = 200
	for i := 0; i < n; i++ {
		clk.t = clk.t.Add(time.Millisecond)
		_ = p.ConsumeMetrics(ctx, gauge("cpu", clk.t, float64(i%3)))
	}
	_ = p.Flush(ctx)
	var weight int64
	passed := 0
	for _, md := range sink.AllMetrics() {
		for _, dp := range points(md) {
			weight += 1 + attrInt(t, dp, AttrSuppressed)
			if attrStr(t, dp, AttrRecordKind) == "sample" && attrStr(t, dp, AttrAction) == "pass" {
				passed++
			}
		}
	}
	if weight != n {
		t.Fatalf("output accounts for %d samples, want %d", weight, n)
	}
	if sink.DataPointCount() >= n/2 || passed != 4 {
		t.Fatalf("ladder did not reduce volume: %d points, %d passed", sink.DataPointCount(), passed)
	}
}

// The processor must agree with the core on every sample verdict.
func TestProcessorMatchesCore(t *testing.T) {
	p, sink, clk := newTest(t, func(c *Config) { c.Defaults.Budget = 50 })
	ref := core.NewFilter(p.cfg.table(), p.cfg.MaxSeries)
	var cfg = p.cfg.seriesFor("m", false)
	rng := rand.New(rand.NewSource(7))
	vals := []float64{0, 1, 2, -1, math.NaN(), math.Inf(1), 1e12}
	ctx := context.Background()
	for i := 0; i < 2000; i++ {
		clk.t = clk.t.Add(time.Duration(rng.Intn(30)) * time.Millisecond)
		ev := clk.t.Add(-time.Duration(rng.Intn(3000)) * time.Millisecond)
		v := float64(rng.Intn(10))
		if rng.Intn(5) == 0 {
			v = vals[rng.Intn(len(vals))]
		}
		md := gauge("m", ev, v)
		id := core.FNV1a64("m{zone=a}")
		if i == 0 {
			ref.Register(id, cfg)
		}
		var want []core.Record
		ref.Observe(&core.Sample{Series: id, EventNs: ev.UnixNano(), ArrivalNs: clk.t.UnixNano(), Value: v},
			func(r *core.Record) { want = append(want, *r) })
		before := sink.DataPointCount()
		_ = p.ConsumeMetrics(ctx, md)
		got := points(sink.AllMetrics()[len(sink.AllMetrics())-1])
		if sink.DataPointCount() == before {
			if len(want) != 0 && !(len(want) == 1 && want[0].Kind != core.KindSample) {
				t.Fatalf("step %d: nothing forwarded, core emitted %d", i, len(want))
			}
			continue
		}
		// every forwarded point carries the verdict of a core record
		for _, dp := range got {
			found := false
			for _, w := range want {
				if int64(w.Verdict.Flags) == attrInt(t, dp, AttrFlags) && int64(w.Verdict.Confidence) == attrInt(t, dp, AttrConfidence) &&
					w.Verdict.Action.String() == attrStr(t, dp, AttrAction) && w.Verdict.Rung.String() == attrStr(t, dp, AttrRung) &&
					int64(w.Verdict.Suppressed) == attrInt(t, dp, AttrSuppressed) && int64(w.Verdict.LagMs) == attrInt(t, dp, AttrLagMs) {
					found = true
				}
			}
			if !found {
				t.Fatalf("step %d: forwarded verdict %v matches no core record %+v", i, dp.Attributes().AsRaw(), want)
			}
		}
	}
}

func TestFactoryAndConfig(t *testing.T) {
	f := NewFactory()
	if f.Type().String() != "plausibility" {
		t.Fatal(f.Type())
	}
	cfg := f.CreateDefaultConfig().(*Config)
	if err := cfg.Validate(); err != nil {
		t.Fatal(err)
	}
	sink := new(consumertest.MetricsSink)
	cfg.TickInterval = 10 * time.Millisecond
	proc, err := f.CreateMetrics(context.Background(), processortest.NewNopSettings(Type), cfg, sink)
	if err != nil {
		t.Fatal(err)
	}
	if err := proc.Start(context.Background(), componentHost{}); err != nil {
		t.Fatal(err)
	}
	_ = proc.ConsumeMetrics(context.Background(), gauge("cpu", time.Now(), 1))
	if err := proc.Shutdown(context.Background()); err != nil {
		t.Fatal(err)
	}
	if sink.DataPointCount() != 1 {
		t.Fatalf("points %d", sink.DataPointCount())
	}
	bad := DefaultConfig()
	bad.ColdMode = "x"
	if bad.Validate() == nil {
		t.Fatal("expected invalid cold_mode")
	}
}

type componentHost struct{}

func (componentHost) GetExtensions() map[component.ID]component.Component { return nil }
