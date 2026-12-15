package processor

import (
	"context"
	"testing"
	"time"

	"go.opentelemetry.io/collector/component/componenttest"
	"go.opentelemetry.io/collector/consumer/consumertest"
	"go.opentelemetry.io/collector/pdata/plog"
	"go.opentelemetry.io/collector/pdata/pmetric"
	"go.opentelemetry.io/collector/processor/processortest"

	"github.com/plausibility/plausibility/go/core"
)

type clock struct{ t time.Time }

func (c *clock) now() time.Time { return c.t }

func gauge(name string, ts time.Time, v float64) pmetric.Metrics {
	md := pmetric.NewMetrics()
	rm := md.ResourceMetrics().AppendEmpty()
	rm.Resource().Attributes().PutStr("service.name", "api")
	m := rm.ScopeMetrics().AppendEmpty().Metrics().AppendEmpty()
	m.SetName(name)
	dp := m.SetEmptyGauge().DataPoints().AppendEmpty()
	dp.SetTimestamp(pcommonTs(ts))
	dp.SetDoubleValue(v)
	dp.Attributes().PutStr("zone", "a")
	return md
}

func points(md pmetric.Metrics) []pmetric.NumberDataPoint {
	var out []pmetric.NumberDataPoint
	for i := 0; i < md.ResourceMetrics().Len(); i++ {
		sms := md.ResourceMetrics().At(i).ScopeMetrics()
		for j := 0; j < sms.Len(); j++ {
			for k := 0; k < sms.At(j).Metrics().Len(); k++ {
				m := sms.At(j).Metrics().At(k)
				var d pmetric.NumberDataPointSlice
				if m.Type() == pmetric.MetricTypeGauge {
					d = m.Gauge().DataPoints()
				} else {
					d = m.Sum().DataPoints()
				}
				for x := 0; x < d.Len(); x++ {
					out = append(out, d.At(x))
				}
			}
		}
	}
	return out
}

func flags(dp pmetric.NumberDataPoint) uint16 {
	v, _ := dp.Attributes().Get("plausibility.flags")
	return uint16(v.Int())
}

func TestVerdictAttributesAndHazards(t *testing.T) {
	c := &clock{time.Unix(1000, 0)}
	cfg := createDefaultConfig().(*Config)
	p := New(cfg, c.now)
	var got []pmetric.NumberDataPoint
	for i := 0; i < 10; i++ {
		c.t = c.t.Add(time.Second)
		out, err := p.ProcessMetrics(context.Background(), gauge("latency", c.t.Add(-10*time.Millisecond), 20))
		if err != nil {
			t.Fatal(err)
		}
		got = append(got, points(out)...)
	}
	if len(got) != 10 {
		t.Fatalf("got %d points", len(got))
	}
	for _, k := range []string{"plausibility.confidence", "plausibility.flags", "plausibility.action",
		"plausibility.suppressed", "plausibility.lag_ms", "plausibility.rung", "plausibility.threshold_version"} {
		if _, ok := got[0].Attributes().Get(k); !ok {
			t.Fatalf("missing attribute %s", k)
		}
	}
	if flags(got[9])&core.HazardMask != 0 {
		t.Fatalf("clean stream flagged: %d", flags(got[9]))
	}
	// delayed sample
	c.t = c.t.Add(time.Second)
	out, _ := p.ProcessMetrics(context.Background(), gauge("latency", c.t.Add(-6*time.Second), 20))
	if f := flags(points(out)[0]); f&core.Delayed == 0 {
		t.Fatalf("delay not flagged: %d", f)
	}
	// silence -> missing via tick
	c.t = c.t.Add(10 * time.Second)
	miss := points(p.Tick())
	if len(miss) != 1 || flags(miss[0])&core.Missing == 0 {
		t.Fatalf("missing not reported: %v", len(miss))
	}
}

func TestSpikeCollapsesAndCounts(t *testing.T) {
	c := &clock{time.Unix(2000, 0)}
	p := New(createDefaultConfig().(*Config), c.now)
	n := 0
	total := int64(0)
	for i := 0; i < 500; i++ {
		c.t = c.t.Add(time.Millisecond)
		out, _ := p.ProcessMetrics(context.Background(), gauge("rps", c.t, 5))
		for _, dp := range points(out) {
			n++
			total++
			if s, ok := dp.Attributes().Get("plausibility.suppressed"); ok {
				total += s.Int()
			}
		}
	}
	for _, dp := range points(p.Flush()) {
		n++
		s, _ := dp.Attributes().Get("plausibility.suppressed")
		total += 1 + s.Int()
	}
	if total != 500 || n >= 100 {
		t.Fatalf("out %d points accounting for %d samples", n, total)
	}
}

func TestLogsDedupByTemplate(t *testing.T) {
	c := &clock{time.Unix(3000, 0)}
	p := New(createDefaultConfig().(*Config), c.now)
	ld := plog.NewLogs()
	lrs := ld.ResourceLogs().AppendEmpty().ScopeLogs().AppendEmpty().LogRecords()
	for i := 0; i < 200; i++ {
		lr := lrs.AppendEmpty()
		lr.Body().SetStr("timeout calling fraud after " + string(rune('0'+i%10)) + "00 ms")
		lr.SetTimestamp(pcommonTs(c.t))
	}
	out, _ := p.ProcessLogs(context.Background(), ld)
	if out.LogRecordCount() >= 50 {
		t.Fatalf("flood not collapsed: %d", out.LogRecordCount())
	}
	if LogTemplate("id 12345 took 3.5 ms") != "id <*> took <*> ms" {
		t.Fatal(LogTemplate("id 12345 took 3.5 ms"))
	}
}

func TestFactoryLifecycle(t *testing.T) {
	f := NewFactory()
	cfg := f.CreateDefaultConfig().(*Config)
	cfg.TickInterval = 5 * time.Millisecond
	if err := cfg.Validate(); err != nil {
		t.Fatal(err)
	}
	sink := new(consumertest.MetricsSink)
	mp, err := f.CreateMetrics(context.Background(), processortest.NewNopSettings(f.Type()), cfg, sink)
	if err != nil {
		t.Fatal(err)
	}
	if err := mp.Start(context.Background(), componenttest.NewNopHost()); err != nil {
		t.Fatal(err)
	}
	if err := mp.ConsumeMetrics(context.Background(), gauge("x", time.Now(), 1)); err != nil {
		t.Fatal(err)
	}
	time.Sleep(20 * time.Millisecond)
	if err := mp.Shutdown(context.Background()); err != nil {
		t.Fatal(err)
	}
	if sink.DataPointCount() < 1 {
		t.Fatal("nothing forwarded")
	}
	bad := &Config{}
	if bad.Validate() == nil {
		t.Fatal("invalid config accepted")
	}
}
