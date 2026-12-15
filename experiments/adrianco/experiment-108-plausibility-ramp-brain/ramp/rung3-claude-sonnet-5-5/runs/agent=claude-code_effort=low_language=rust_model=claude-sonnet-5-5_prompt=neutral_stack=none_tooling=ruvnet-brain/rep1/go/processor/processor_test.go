package plausibilityprocessor

import (
	"context"
	"testing"
	"time"

	"go.opentelemetry.io/collector/consumer/consumertest"
	"go.opentelemetry.io/collector/pdata/pcommon"
	"go.opentelemetry.io/collector/pdata/plog"
	"go.opentelemetry.io/collector/pdata/pmetric"
	"go.opentelemetry.io/collector/processor/processortest"

	"plausibility/core"
)

type clock struct{ t time.Time }

func (c *clock) now() time.Time { return c.t }

func metricsOf(name string, ts time.Time, vals ...float64) pmetric.Metrics {
	md := pmetric.NewMetrics()
	m := md.ResourceMetrics().AppendEmpty().ScopeMetrics().AppendEmpty().Metrics().AppendEmpty()
	m.SetName(name)
	g := m.SetEmptyGauge()
	for _, v := range vals {
		dp := g.DataPoints().AppendEmpty()
		dp.SetTimestamp(pcommon.NewTimestampFromTime(ts))
		dp.SetDoubleValue(v)
	}
	return md
}

func points(md pmetric.Metrics) []pmetric.NumberDataPoint {
	var out []pmetric.NumberDataPoint
	rms := md.ResourceMetrics()
	for i := 0; i < rms.Len(); i++ {
		ms := rms.At(i).ScopeMetrics()
		for j := 0; j < ms.Len(); j++ {
			for k := 0; k < ms.At(j).Metrics().Len(); k++ {
				dps := ms.At(j).Metrics().At(k).Gauge().DataPoints()
				for d := 0; d < dps.Len(); d++ {
					out = append(out, dps.At(d))
				}
			}
		}
	}
	return out
}

func intAttr(dp pmetric.NumberDataPoint, k string) int64 {
	v, _ := dp.Attributes().Get(k)
	return v.Int()
}

func TestAnnotatesCleanAndNaN(t *testing.T) {
	ck := &clock{time.Unix(1000, 0)}
	e := newEngine(defaultConfig(), ck.now)
	md, _ := e.processMetrics(context.Background(), metricsOf("temp", ck.t, 1.5, 2.5))
	dps := points(md)
	if intAttr(dps[0], AttrConfidence) != 255 || intAttr(dps[0], AttrFlags) != 0 {
		t.Fatal("clean sample not annotated with full confidence")
	}
	ck.t = ck.t.Add(time.Second)
	md, _ = e.processMetrics(context.Background(), metricsOf("temp", ck.t, nan()))
	dps = points(md)
	if intAttr(dps[0], AttrFlags)&int64(core.FCorrupted) == 0 || intAttr(dps[0], AttrConfidence) != 55 {
		t.Fatalf("NaN not flagged: %v", dps[0].Attributes().AsRaw())
	}
}

func nan() float64 { z := 0.0; return z / z }

func TestDelayedByEventTime(t *testing.T) {
	cfg := defaultConfig()
	cfg.LagLimit = time.Second
	ck := &clock{time.Unix(1000, 0)}
	e := newEngine(cfg, ck.now)
	md, _ := e.processMetrics(context.Background(), metricsOf("temp", ck.t.Add(-10*time.Second), 1))
	dp := points(md)[0]
	if intAttr(dp, AttrFlags)&int64(core.FDelayed) == 0 || intAttr(dp, AttrLagMs) != 10000 {
		t.Fatalf("%v", dp.Attributes().AsRaw())
	}
}

func TestFloodIsSuppressedVisibly(t *testing.T) {
	cfg := defaultConfig()
	cfg.Budget = 5
	ck := &clock{time.Unix(1000, 0)}
	e := newEngine(cfg, ck.now)
	vals := make([]float64, 100)
	for i := range vals {
		vals[i] = 3
	}
	md, _ := e.processMetrics(context.Background(), metricsOf("flood", ck.t, vals...))
	ck.t = ck.t.Add(5 * time.Second)
	md2, _ := e.processMetrics(context.Background(), metricsOf("other", ck.t, 1))
	var total int64
	for _, dp := range append(points(md), points(md2)...) {
		if _, ok := dp.Attributes().Get(AttrSuppressed); ok && dp.Timestamp() != 0 {
			total += 1 + intAttr(dp, AttrSuppressed)
		}
	}
	if total != 101 { // 100 flood samples + 1 other
		t.Fatalf("accounted %d, want 101", total)
	}
	if len(points(md)) >= 100 {
		t.Fatal("expected data points to be absorbed")
	}
}

func TestLogFloodDeduplicates(t *testing.T) {
	cfg := defaultConfig()
	cfg.Budget = 3
	ck := &clock{time.Unix(1000, 0)}
	e := newEngine(cfg, ck.now)
	ld := plog.NewLogs()
	recs := ld.ResourceLogs().AppendEmpty().ScopeLogs().AppendEmpty().LogRecords()
	for i := 0; i < 50; i++ {
		lr := recs.AppendEmpty()
		lr.SetTimestamp(pcommon.NewTimestampFromTime(ck.t))
		lr.Body().SetStr("connection to 10.0.0." + string(rune('0'+i%10)) + " refused")
	}
	out, _ := e.processLogs(context.Background(), ld)
	ck.t = ck.t.Add(3 * time.Second)
	out2, _ := e.processLogs(context.Background(), plog.NewLogs())
	total := int64(0)
	for _, l := range []plog.Logs{out, out2} {
		rls := l.ResourceLogs()
		for i := 0; i < rls.Len(); i++ {
			lrs := rls.At(i).ScopeLogs().At(0).LogRecords()
			for j := 0; j < lrs.Len(); j++ {
				v, ok := lrs.At(j).Attributes().Get(AttrSuppressed)
				if ok {
					total += 1 + v.Int()
				}
			}
		}
	}
	if total != 50 {
		t.Fatalf("accounted %d of 50 log records", total)
	}
}

func TestFactoryBuildsProcessors(t *testing.T) {
	f := NewFactory()
	cfg := f.CreateDefaultConfig()
	if err := cfg.(*Config).Validate(); err != nil {
		t.Fatal(err)
	}
	sink := new(consumertest.MetricsSink)
	p, err := f.CreateMetrics(context.Background(), processortest.NewNopSettings(Type), cfg, sink)
	if err != nil {
		t.Fatal(err)
	}
	if err := p.ConsumeMetrics(context.Background(), metricsOf("x", time.Now(), 1)); err != nil {
		t.Fatal(err)
	}
	if sink.DataPointCount() != 1 {
		t.Fatalf("got %d points", sink.DataPointCount())
	}
	if _, err := f.CreateLogs(context.Background(), processortest.NewNopSettings(Type), cfg, new(consumertest.LogsSink)); err != nil {
		t.Fatal(err)
	}
}
