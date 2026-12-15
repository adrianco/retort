package processor

import (
	"context"
	"sync"
	"testing"

	"github.com/plausibility/plausibility/go/core"
)

type sinkM struct {
	mu  sync.Mutex
	pts []DataPoint
}

func (s *sinkM) ConsumeMetrics(_ context.Context, m Metrics) error {
	s.mu.Lock()
	s.pts = append(s.pts, m.Points...)
	s.mu.Unlock()
	return nil
}

type sinkL struct{ recs []LogRecord }

func (s *sinkL) ConsumeLogs(_ context.Context, l Logs) error {
	s.recs = append(s.recs, l.Records...)
	return nil
}

func count(pts []DataPoint) int64 {
	var n int64
	for _, p := range pts {
		if p.Attributes[AttrKind] != "missing" {
			n += 1 + p.Attributes[AttrSuppressed].(int64)
		}
	}
	return n
}

func TestMetricsAnnotatedAndDelayed(t *testing.T) {
	now := int64(10e9)
	m := &sinkM{}
	p := New(Config{Params: core.DefaultParams()}, func() int64 { return now }, m, nil)
	attrs := map[string]any{"service": "api", "zone": "a"}
	_ = p.ConsumeMetrics(context.Background(), Metrics{Points: []DataPoint{{Metric: "latency", Attributes: attrs, TimeUnixNs: now - 5e6, Value: 1}}})
	now += 1e9
	_ = p.ConsumeMetrics(context.Background(), Metrics{Points: []DataPoint{{Metric: "latency", Attributes: attrs, TimeUnixNs: now - 5e9, Value: 1}}})
	if len(m.pts) != 2 {
		t.Fatalf("%d points", len(m.pts))
	}
	if m.pts[0].Attributes[AttrConfidence] != int64(255) || m.pts[0].Attributes[AttrAction] != "pass" || m.pts[0].Attributes["service"] != "api" {
		t.Fatalf("%v", m.pts[0].Attributes)
	}
	if m.pts[1].Attributes[AttrFlags].(int64)&int64(core.Delayed|core.OutOfOrder) == 0 {
		t.Fatalf("%v", m.pts[1].Attributes)
	}
}

func TestLogFloodCollapsesAndCounts(t *testing.T) {
	now := int64(1e9)
	l := &sinkL{}
	m := &sinkM{}
	p := New(Config{Params: core.DefaultParams()}, func() int64 { return now }, m, l)
	var recs []LogRecord
	for i := 0; i < 500; i++ {
		recs = append(recs, LogRecord{Body: "timeout calling payment after 30 ms", TimeUnixNs: now})
	}
	_ = p.ConsumeLogs(context.Background(), Logs{Records: recs})
	_ = p.Flush(context.Background())
	if len(l.recs) >= 100 {
		t.Fatalf("flood not reduced: %d records", len(l.recs))
	}
	var pts []DataPoint
	for _, r := range l.recs {
		pts = append(pts, DataPoint{Attributes: r.Attributes})
	}
	pts = append(pts, m.pts...)
	if got := count(pts); got != 500 {
		t.Fatalf("accounted %d of 500", got)
	}
}

func TestPanicFailsOpen(t *testing.T) {
	m := &sinkM{}
	p := New(Config{Params: core.DefaultParams()}, func() int64 { return 1e9 }, m, nil)
	p.observeF = func(*core.Filter, *core.Sample, core.Sink) { panic("boom") }
	_ = p.ConsumeMetrics(context.Background(), Metrics{Points: []DataPoint{{Metric: "x", Value: 1}, {Metric: "y", Value: 2}}})
	if len(m.pts) != 2 || m.pts[0].Attributes[AttrFlags] != int64(core.Unchecked) || p.Health()["plausibility.panics"] != 1 {
		t.Fatalf("%v", m.pts)
	}
}

func TestCardinalityCap(t *testing.T) {
	prm := core.DefaultParams()
	prm.MaxSeries = 1
	m := &sinkM{}
	p := New(Config{Params: prm}, func() int64 { return 1e9 }, m, nil)
	_ = p.ConsumeMetrics(context.Background(), Metrics{Points: []DataPoint{{Metric: "a", TimeUnixNs: 1e9, Value: 1}, {Metric: "b", TimeUnixNs: 1e9, Value: 2}}})
	if m.pts[1].Attributes[AttrFlags] != int64(core.Unchecked) || m.pts[1].Metric != "b" || p.Health()["plausibility.overflow_series"] != 1 {
		t.Fatalf("%+v", m.pts[1])
	}
}

func TestConcurrentConsumers(t *testing.T) {
	m := &sinkM{}
	var mu sync.Mutex
	now := int64(0)
	p := New(Config{Params: core.DefaultParams()}, func() int64 { mu.Lock(); defer mu.Unlock(); now += 1e6; return now }, m, nil)
	var wg sync.WaitGroup
	for g := 0; g < 8; g++ {
		wg.Add(1)
		go func(g int) {
			defer wg.Done()
			for i := 0; i < 200; i++ {
				_ = p.ConsumeMetrics(context.Background(), Metrics{Points: []DataPoint{{Metric: "m", Attributes: map[string]any{"g": g}, TimeUnixNs: int64(i) * 1e6, Value: float64(i)}}})
			}
		}(g)
	}
	wg.Wait()
	_ = p.Flush(context.Background())
	if got := count(m.pts); got != 1600 {
		t.Fatalf("accounted %d of 1600", got)
	}
}
