package plausibilityprocessor

import (
	"context"
	"math"
	"testing"
	"time"

	"go.opentelemetry.io/collector/pdata/pcommon"
	"go.opentelemetry.io/collector/pdata/pmetric"

	"plausibility/core"
)

// gaugeBatch builds one batch with one gauge metric and one point per (time, value).
func gaugeBatch(points []struct {
	t time.Time
	v float64
}) pmetric.Metrics {
	md := pmetric.NewMetrics()
	m := md.ResourceMetrics().AppendEmpty().ScopeMetrics().AppendEmpty().Metrics().AppendEmpty()
	m.SetName("api.latency_ms")
	dps := m.SetEmptyGauge().DataPoints()
	for _, p := range points {
		dp := dps.AppendEmpty()
		dp.SetTimestamp(pcommon.NewTimestampFromTime(p.t))
		dp.SetDoubleValue(p.v)
	}
	return md
}

func newTestProcessor(now time.Time, cfg Config) *plausProc {
	cc := cfg.coreConfig()
	return &plausProc{
		f:       core.New(cc),
		now:     func() time.Time { return now },
		maxKeys: cc.MaxSeries,
		keys:    make(map[uint64]string),
	}
}

func attr(dp pmetric.NumberDataPoint, k string) (pcommon.Value, bool) {
	return dp.Attributes().Get(k)
}

func TestCleanPointsGetFullConfidenceVerdict(t *testing.T) {
	base := time.Unix(1000, 0)
	p := newTestProcessor(base.Add(time.Second), Config{})
	var pts []struct {
		t time.Time
		v float64
	}
	for i := 0; i < 5; i++ {
		pts = append(pts, struct {
			t time.Time
			v float64
		}{base.Add(time.Duration(i) * time.Second), float64(100 + i)})
	}
	md, err := p.processMetrics(context.Background(), gaugeBatch(pts))
	if err != nil {
		t.Fatal(err)
	}
	dps := md.ResourceMetrics().At(0).ScopeMetrics().At(0).Metrics().At(0).Gauge().DataPoints()
	if dps.Len() != 5 {
		t.Fatalf("want 5 points kept, got %d", dps.Len())
	}
	for i := 0; i < dps.Len(); i++ {
		dp := dps.At(i)
		c, ok := attr(dp, attrConfidence)
		if !ok || c.Int() != 255 {
			t.Fatalf("point %d: confidence %v", i, c.AsRaw())
		}
		if a, _ := attr(dp, attrAction); a.Str() != "pass" {
			t.Fatalf("point %d: action %q", i, a.Str())
		}
	}
}

func TestCorruptedValueIsFlaggedInAttributes(t *testing.T) {
	base := time.Unix(1000, 0)
	p := newTestProcessor(base, Config{})
	md, err := p.processMetrics(context.Background(), gaugeBatch([]struct {
		t time.Time
		v float64
	}{{base, math.NaN()}}))
	if err != nil {
		t.Fatal(err)
	}
	dp := md.ResourceMetrics().At(0).ScopeMetrics().At(0).Metrics().At(0).Gauge().DataPoints().At(0)
	f, _ := attr(dp, attrFlags)
	if uint16(f.Int())&core.FlagCorrupted == 0 {
		t.Fatalf("flags %d lack CORRUPTED", f.Int())
	}
}

func TestSpikeLadderRemovesPointsAndCountsThemOnTheNextRecord(t *testing.T) {
	base := time.Unix(1000, 0)
	cfg := Config{Budget: 2, SampleKeep: 1000}
	p := newTestProcessor(base, cfg)
	var pts []struct {
		t time.Time
		v float64
	}
	// 30 identical values inside one one-second window: the ladder escalates to dedup and beyond.
	for i := 0; i < 30; i++ {
		pts = append(pts, struct {
			t time.Time
			v float64
		}{base.Add(time.Duration(i) * 10 * time.Millisecond), 7})
	}
	md, err := p.processMetrics(context.Background(), gaugeBatch(pts))
	if err != nil {
		t.Fatal(err)
	}
	kept := md.ResourceMetrics().At(0).ScopeMetrics().At(0).Metrics().At(0).Gauge().DataPoints()
	if kept.Len() >= 30 {
		t.Fatalf("ladder should remove points, kept %d", kept.Len())
	}
	// Flush the pending aggregate by moving time forward, then count everything.
	later := base.Add(10 * time.Second)
	p.now = func() time.Time { return later }
	flush, err := p.processMetrics(context.Background(), pmetric.NewMetrics())
	if err != nil {
		t.Fatal(err)
	}
	total := 0
	count := func(dps pmetric.NumberDataPointSlice) {
		for i := 0; i < dps.Len(); i++ {
			dp := dps.At(i)
			f, _ := attr(dp, attrFlags)
			if uint16(f.Int())&core.FlagMissing != 0 {
				continue
			}
			s, _ := attr(dp, attrSuppressed)
			total += int(s.Int()) + 1
		}
	}
	count(kept)
	rms := flush.ResourceMetrics()
	for i := 0; i < rms.Len(); i++ {
		ms := rms.At(i).ScopeMetrics().At(0).Metrics()
		for j := 0; j < ms.Len(); j++ {
			if ms.At(j).Type() == pmetric.MetricTypeGauge {
				count(ms.At(j).Gauge().DataPoints())
			}
		}
	}
	if total != 30 {
		t.Fatalf("every input point must be counted: got %d of 30", total)
	}
}

func TestPanicInJudgementFailsOpenAsUnchecked(t *testing.T) {
	base := time.Unix(1000, 0)
	p := newTestProcessor(base, Config{})
	p.judgeHook = func() { panic("injected") }
	md, err := p.processMetrics(context.Background(), gaugeBatch([]struct {
		t time.Time
		v float64
	}{{base, 1}, {base.Add(time.Second), 2}}))
	if err != nil {
		t.Fatal(err)
	}
	dps := md.ResourceMetrics().At(0).ScopeMetrics().At(0).Metrics().At(0).Gauge().DataPoints()
	if dps.Len() != 2 {
		t.Fatalf("telemetry must pass through: kept %d of 2", dps.Len())
	}
	for i := 0; i < dps.Len(); i++ {
		f, _ := attr(dps.At(i), attrFlags)
		if uint16(f.Int()) != core.FlagUnchecked {
			t.Fatalf("point %d: flags %d, want UNCHECKED", i, f.Int())
		}
	}
}

func TestFactoryType(t *testing.T) {
	f := NewFactory()
	if f.Type().String() != "plausibility" {
		t.Fatalf("type %q", f.Type())
	}
}
