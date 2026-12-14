package processor

import (
	"math"
	"testing"

	"plausibility/core"
)

const sec = int64(1_000_000_000)

func table() core.Table {
	t := core.DefaultTable()
	t.Default = core.SeriesConfig{ExpectedIntervalNs: sec, Min: 0, Max: 1000, MaxStep: math.Inf(1), LagLimitNs: 2 * sec, Budget: 5}
	return t
}

func TestAttributesAttached(t *testing.T) {
	p := New(Config{MaxSeries: 10, Table: table()})
	out := p.ConsumeMetrics([]NumberDataPoint{
		{Metric: "rps", Attributes: map[string]any{"zone": "a"}, TimeUnixNano: 0, ObservedUnixNano: 3 * sec, Value: 5},
		{Metric: "rps", Attributes: map[string]any{"zone": "b"}, TimeUnixNano: sec, ObservedUnixNano: 3 * sec, Value: 5000},
	})
	if len(out) != 2 {
		t.Fatalf("got %d points", len(out))
	}
	if out[0].Attributes[AttrFlags].(int64) != int64(core.Delayed) || out[0].Attributes["zone"] != "a" {
		t.Fatalf("attrs %v", out[0].Attributes)
	}
	if out[1].Attributes[AttrFlags].(int64)&int64(core.Corrupted) == 0 {
		t.Fatal("corrupted not flagged")
	}
	if out[0].Attributes[AttrAction] != "annotate" || out[0].Attributes[AttrRung] != "pass" {
		t.Fatal("action/rung")
	}
}

func TestSeriesIDIgnoresOrderAndVerdictAttrs(t *testing.T) {
	a := SeriesID("m", map[string]any{"x": "1", "y": "2"})
	b := SeriesID("m", map[string]any{"y": "2", "x": "1", AttrFlags: int64(3)})
	if a != b || a == SeriesID("m", map[string]any{"x": "2", "y": "2"}) {
		t.Fatal("series id")
	}
}

func TestLogFloodCollapsesWithExactCounts(t *testing.T) {
	p := New(Config{MaxSeries: 10, Table: table()})
	var logs []LogRecord
	for i := 0; i < 500; i++ {
		ts := int64(i) * 1_000_000
		logs = append(logs, LogRecord{Body: "timeout calling fraud-b after " + itoa(int64(i)) + "ms", TimeUnixNano: ts, ObservedUnixNano: ts})
	}
	out := p.ConsumeLogs(logs)
	_, rest := p.Shutdown()
	out = append(out, rest...)
	if len(out) > 120 { // 5 pass + 1 run + 1 summary + 420/4 sampled
		t.Fatalf("flood not collapsed: %d records", len(out))
	}
	var total int64
	for _, l := range out {
		if c, ok := l.Attributes[AttrCount]; ok {
			total += c.(int64)
		} else {
			total++
		}
		if l.Body != "timeout calling fraud-b after <*>" {
			t.Fatalf("template %q", l.Body)
		}
	}
	if total != 500 {
		t.Fatalf("count %d", total)
	}
}

func TestPanicFailsOpen(t *testing.T) {
	p := New(Config{MaxSeries: 10, Table: table()})
	n := 0
	p.testHook = func() {
		n++
		if n == 2 {
			panic("boom")
		}
	}
	in := []NumberDataPoint{{Metric: "a", Value: 1}, {Metric: "b", Value: 2}, {Metric: "c", Value: 3}}
	out := p.ConsumeMetrics(in)
	if len(out) != 3 {
		t.Fatalf("got %d", len(out))
	}
	for _, d := range out[1:] {
		if d.Attributes[AttrFlags].(int64) != int64(core.Unchecked) {
			t.Fatalf("not unchecked: %v", d.Attributes)
		}
	}
	found := false
	for _, m := range p.SelfMetrics(0) {
		if m.Metric == "plausibility.filter.panics" && m.Value == 1 {
			found = true
		}
	}
	if !found {
		t.Fatal("panic not counted")
	}
}

func TestTickReportsMissing(t *testing.T) {
	p := New(Config{MaxSeries: 10, Table: table()})
	p.ConsumeMetrics([]NumberDataPoint{{Metric: "a", Value: 1}})
	pts, _ := p.Tick(10 * sec)
	if len(pts) != 1 || pts[0].Attributes[AttrKind] != "missing" || pts[0].Attributes[AttrConfidence].(int64) != 0 {
		t.Fatalf("%+v", pts)
	}
}
