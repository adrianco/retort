package plausprocessor

import (
	"context"
	"testing"
	"time"

	"go.opentelemetry.io/collector/consumer"
	"go.opentelemetry.io/collector/pdata/pcommon"
	"go.opentelemetry.io/collector/pdata/pmetric"
)

// capture collects every batch forwarded downstream.
type capture struct{ batches []pmetric.Metrics }

func (c *capture) sink(t *testing.T) consumer.Metrics {
	cm, err := consumer.NewMetrics(func(_ context.Context, md pmetric.Metrics) error {
		c.batches = append(c.batches, md)
		return nil
	})
	if err != nil {
		t.Fatal(err)
	}
	return cm
}

// gaugeBatch builds one gauge metric with one data point per value at 1 s spacing from t0.
func gaugeBatch(name string, t0 time.Time, values []float64) pmetric.Metrics {
	md := pmetric.NewMetrics()
	rm := md.ResourceMetrics().AppendEmpty()
	rm.Resource().Attributes().PutStr("service.name", "api")
	m := rm.ScopeMetrics().AppendEmpty().Metrics().AppendEmpty()
	m.SetName(name)
	dps := m.SetEmptyGauge().DataPoints()
	for i, v := range values {
		dp := dps.AppendEmpty()
		dp.SetDoubleValue(v)
		dp.SetTimestamp(pcommon.Timestamp(uint64(t0.Add(time.Duration(i) * time.Second).UnixNano())))
	}
	return md
}

func newTestProcessor(t *testing.T, cap *capture, budget uint64) *plausProcessor {
	cfg := DefaultConfig()
	cfg.Budget = budget
	cfg.ExpectedInterval = 0
	p, err := newProcessor(cfg, cap.sink(t))
	if err != nil {
		t.Fatal(err)
	}
	return p
}

func allDataPoints(batches []pmetric.Metrics) []pmetric.NumberDataPoint {
	var out []pmetric.NumberDataPoint
	for _, md := range batches {
		rms := md.ResourceMetrics()
		for i := 0; i < rms.Len(); i++ {
			sms := rms.At(i).ScopeMetrics()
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
	}
	return out
}

func TestVerdictAttributesOnPassingSamples(t *testing.T) {
	var cap capture
	p := newTestProcessor(t, &cap, 100)
	p.Start(context.Background(), nil)
	if err := p.ConsumeMetrics(context.Background(), gaugeBatch("cpu", time.Now().Add(-time.Hour), []float64{1, 2, 3})); err != nil {
		t.Fatal(err)
	}
	_ = p.Shutdown(context.Background())
	dps := allDataPoints(cap.batches)
	if len(dps) != 3 {
		t.Fatalf("got %d data points", len(dps))
	}
	for _, dp := range dps {
		c, ok := dp.Attributes().Get("plausibility.confidence")
		if !ok || c.Int() != 255 {
			t.Fatalf("confidence attribute: %v %v", ok, c)
		}
		a, _ := dp.Attributes().Get("plausibility.action")
		if a.Str() != "pass" {
			t.Fatalf("action %q", a.Str())
		}
	}
}

func TestSpikeIsSummarisedAndAccountedFor(t *testing.T) {
	var cap capture
	p := newTestProcessor(t, &cap, 2)
	ctx := context.Background()
	values := make([]float64, 50)
	for i := range values {
		values[i] = float64(i % 5)
	}
	if err := p.ConsumeMetrics(ctx, gaugeBatch("req", time.Now().Add(-time.Hour), values)); err != nil {
		t.Fatal(err)
	}
	_ = p.Shutdown(ctx)

	total := int64(0)
	sawLadder := false
	for _, dp := range allDataPoints(cap.batches) {
		count := int64(1)
		if c, ok := dp.Attributes().Get("plausibility.count"); ok {
			count = c.Int()
		}
		total += count
		a, _ := dp.Attributes().Get("plausibility.action")
		if a.Str() == "summarise" || a.Str() == "sample" || a.Str() == "dedup" {
			sawLadder = true
		}
	}
	if total != 50 {
		t.Fatalf("accounted %d of 50 samples", total)
	}
	if !sawLadder {
		t.Fatal("spike did not reach the ladder")
	}
}

func TestNonNumberMetricsPassThroughUnchanged(t *testing.T) {
	md := pmetric.NewMetrics()
	m := md.ResourceMetrics().AppendEmpty().ScopeMetrics().AppendEmpty().Metrics().AppendEmpty()
	m.SetName("latency")
	m.SetEmptyHistogram().DataPoints().AppendEmpty().SetCount(7)
	var cap capture
	p := newTestProcessor(t, &cap, 100)
	if err := p.ConsumeMetrics(context.Background(), md); err != nil {
		t.Fatal(err)
	}
	if len(cap.batches) != 1 {
		t.Fatalf("batches %d", len(cap.batches))
	}
	got := cap.batches[0].ResourceMetrics().At(0).ScopeMetrics().At(0).Metrics().At(0)
	if got.Name() != "latency" || got.Histogram().DataPoints().At(0).Count() != 7 {
		t.Fatalf("histogram not passed through: %v", got.Name())
	}
}

func TestMissingUpdateIsReportedWhenIntervalConfigured(t *testing.T) {
	cfg := DefaultConfig()
	cfg.ExpectedInterval = time.Second
	var cap capture
	p, err := newProcessor(cfg, cap.sink(t))
	if err != nil {
		t.Fatal(err)
	}
	ctx := context.Background()
	start := time.Now().Add(-time.Hour)
	if err := p.ConsumeMetrics(ctx, gaugeBatch("g", start, []float64{1})); err != nil {
		t.Fatal(err)
	}
	// A later batch with no points for this series: the tick raises MISSING.
	empty := pmetric.NewMetrics()
	empty.ResourceMetrics().AppendEmpty()
	if err := p.ConsumeMetrics(ctx, empty); err != nil {
		t.Fatal(err)
	}
	found := false
	for _, dp := range allDataPoints(cap.batches) {
		if f, ok := dp.Attributes().Get("plausibility.flags"); ok && f.Int()&1 != 0 {
			found = true
		}
	}
	if !found {
		t.Fatal("no MISSING record")
	}
}

func TestConfigValidation(t *testing.T) {
	cfg := DefaultConfig()
	cfg.Budget = 0
	if err := cfg.Validate(); err == nil {
		t.Fatal("expected error")
	}
	if NewFactory().Type().String() != "plausibility" {
		t.Fatal("type name")
	}
}
