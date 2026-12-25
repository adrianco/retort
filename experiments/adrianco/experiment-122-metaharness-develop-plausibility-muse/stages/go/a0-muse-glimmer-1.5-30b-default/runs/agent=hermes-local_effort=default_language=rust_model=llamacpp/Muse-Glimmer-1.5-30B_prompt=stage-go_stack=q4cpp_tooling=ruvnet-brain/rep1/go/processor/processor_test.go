package processor

import (
	"context"
	"sync"
	"testing"
	"time"

	"go.opentelemetry.io/collector/component"
	"go.opentelemetry.io/collector/consumer"
	"go.opentelemetry.io/collector/pdata/pcommon"
	"go.opentelemetry.io/collector/pdata/plog"
	"go.opentelemetry.io/collector/pdata/pmetric"
	"go.opentelemetry.io/collector/processor"
)

type captureMetrics struct {
	mu   sync.Mutex
	last pmetric.Metrics
	n    int
}

func (c *captureMetrics) Capabilities() consumer.Capabilities {
	return consumer.Capabilities{MutatesData: false}
}
func (c *captureMetrics) ConsumeMetrics(_ context.Context, md pmetric.Metrics) error {
	c.mu.Lock()
	defer c.mu.Unlock()
	c.n++
	cp := pmetric.NewMetrics()
	md.CopyTo(cp)
	c.last = cp
	return nil
}

type captureLogs struct {
	mu   sync.Mutex
	last plog.Logs
	n    int
}

func (c *captureLogs) Capabilities() consumer.Capabilities {
	return consumer.Capabilities{MutatesData: false}
}
func (c *captureLogs) ConsumeLogs(_ context.Context, ld plog.Logs) error {
	c.mu.Lock()
	defer c.mu.Unlock()
	c.n++
	cp := plog.NewLogs()
	ld.CopyTo(cp)
	c.last = cp
	return nil
}

func testSettings() processor.Settings {
	return processor.Settings{ID: component.NewID(processorType)}
}

func mustCreateMetrics(t *testing.T, cfg *Config) (processor.Metrics, *captureMetrics) {
	t.Helper()
	cap := &captureMetrics{}
	p, err := NewFactory().CreateMetrics(context.Background(), testSettings(), cfg, cap)
	if err != nil {
		t.Fatalf("CreateMetrics: %v", err)
	}
	return p, cap
}

func mustCreateLogs(t *testing.T, cfg *Config) (processor.Logs, *captureLogs) {
	t.Helper()
	cap := &captureLogs{}
	p, err := NewFactory().CreateLogs(context.Background(), testSettings(), cfg, cap)
	if err != nil {
		t.Fatalf("CreateLogs: %v", err)
	}
	return p, cap
}

func gaugeMetrics(name string, values []float64, label string) pmetric.Metrics {
	md := pmetric.NewMetrics()
	rm := md.ResourceMetrics().AppendEmpty()
	sm := rm.ScopeMetrics().AppendEmpty()
	m := sm.Metrics().AppendEmpty()
	m.SetName(name)
	dps := m.SetEmptyGauge().DataPoints()
	base := time.Unix(1700000000, 0)
	for i, v := range values {
		dp := dps.AppendEmpty()
		if label != "" {
			dp.Attributes().PutStr("label", label)
		}
		dp.SetDoubleValue(v)
		dp.SetTimestamp(pcommon.NewTimestampFromTime(base.Add(time.Duration(i) * time.Millisecond)))
	}
	return md
}

func intAttr(t *testing.T, m pcommon.Map, key string) int64 {
	t.Helper()
	v, ok := m.Get(key)
	if !ok {
		t.Fatalf("missing attribute %s", key)
	}
	if v.Type() != pcommon.ValueTypeInt {
		t.Fatalf("attribute %s type %v, want Int", key, v.Type())
	}
	return v.Int()
}

func strAttr(t *testing.T, m pcommon.Map, key string) string {
	t.Helper()
	v, ok := m.Get(key)
	if !ok {
		t.Fatalf("missing attribute %s", key)
	}
	if v.Type() != pcommon.ValueTypeStr {
		t.Fatalf("attribute %s type %v, want Str", key, v.Type())
	}
	return v.Str()
}

func allGaugePoints(md pmetric.Metrics) []pmetric.NumberDataPoint {
	var out []pmetric.NumberDataPoint
	for i := 0; i < md.ResourceMetrics().Len(); i++ {
		for j := 0; j < md.ResourceMetrics().At(i).ScopeMetrics().Len(); j++ {
			for k := 0; k < md.ResourceMetrics().At(i).ScopeMetrics().At(j).Metrics().Len(); k++ {
				m := md.ResourceMetrics().At(i).ScopeMetrics().At(j).Metrics().At(k)
				if m.Type() == pmetric.MetricTypeGauge {
					for d := 0; d < m.Gauge().DataPoints().Len(); d++ {
						out = append(out, m.Gauge().DataPoints().At(d))
					}
				}
			}
		}
	}
	return out
}

func TestFactoryDefaultsAndMaxSeriesValidation(t *testing.T) {
	f := NewFactory()
	if f.Type().String() != "plausibility" {
		t.Fatalf("type = %q, want plausibility", f.Type().String())
	}
	cfg, ok := f.CreateDefaultConfig().(*Config)
	if !ok {
		t.Fatalf("default config type %T", f.CreateDefaultConfig())
	}
	if cfg.MaxSeries != 100000 || cfg.TableVersion != 0 || cfg.TableFile != "" {
		t.Fatalf("defaults = %+v", cfg)
	}
	if _, err := NewFactory().CreateMetrics(context.Background(), testSettings(), &Config{MaxSeries: 0}, &captureMetrics{}); err == nil {
		t.Fatal("max_series=0 should be rejected")
	}
	_ = component.StabilityLevelAlpha
}

func TestCleanGaugePointsUnchecked(t *testing.T) {
	p, cap := mustCreateMetrics(t, &Config{MaxSeries: 100000})
	if p.Capabilities() != (consumer.Capabilities{MutatesData: true}) {
		t.Fatalf("capabilities = %+v", p.Capabilities())
	}
	if err := p.ConsumeMetrics(context.Background(), gaugeMetrics("temp", []float64{1.0, 2.0}, "")); err != nil {
		t.Fatal(err)
	}
	pts := allGaugePoints(cap.last)
	if len(pts) != 2 {
		t.Fatalf("forwarded %d points, want 2", len(pts))
	}
	for _, dp := range pts {
		if got := intAttr(t, dp.Attributes(), "plausibility.confidence"); got != 223 {
			t.Fatalf("confidence = %d, want 223", got)
		}
		if got := intAttr(t, dp.Attributes(), "plausibility.flags"); got != 1024 {
			t.Fatalf("flags = %d, want 1024 (UNCHECKED)", got)
		}
		if got := strAttr(t, dp.Attributes(), "plausibility.action"); got != "ANNOTATE" {
			t.Fatalf("action = %q, want ANNOTATE", got)
		}
		if got := strAttr(t, dp.Attributes(), "plausibility.record"); got != "sample" {
			t.Fatalf("record = %q, want sample", got)
		}
		if strAttr(t, dp.Attributes(), "plausibility.series") == "" {
			t.Fatal("empty plausibility.series")
		}
	}
}

func TestTooRapidRunEmitted(t *testing.T) {
	p, cap := mustCreateMetrics(t, &Config{MaxSeries: 100000})
	values := make([]float64, 26)
	for i := range values[:25] {
		values[i] = 1.0
	}
	values[25] = 2.0
	if err := p.ConsumeMetrics(context.Background(), gaugeMetrics("burst", values, "")); err != nil {
		t.Fatal(err)
	}
	pts := allGaugePoints(cap.last)
	foundRapid := false
	foundRun := false
	for _, dp := range pts {
		if intAttr(t, dp.Attributes(), "plausibility.flags")&32 != 0 {
			foundRapid = true
		}
		if strAttr(t, dp.Attributes(), "plausibility.record") == "run" {
			foundRun = true
			if intAttr(t, dp.Attributes(), "plausibility.flags")&32 == 0 {
				t.Fatal("run record missing TOO_RAPID flag 32")
			}
		}
	}
	if !foundRapid {
		t.Fatal("no point with TOO_RAPID flag 32")
	}
	if !foundRun {
		t.Fatal("no run record emitted")
	}
}

func logLogs() plog.Logs {
	ld := plog.NewLogs()
	rl := ld.ResourceLogs().AppendEmpty()
	sl := rl.ScopeLogs().AppendEmpty()
	sl.Scope().SetName("test-scope")
	base := time.Unix(1700000000, 0)
	for i := 0; i < 2; i++ {
		lr := sl.LogRecords().AppendEmpty()
		lr.Body().SetStr("hello")
		lr.Attributes().PutStr("k", "v")
		lr.SetTimestamp(pcommon.NewTimestampFromTime(base.Add(time.Duration(i) * time.Millisecond)))
	}
	return ld
}

func TestLogsStamped(t *testing.T) {
	p, cap := mustCreateLogs(t, &Config{MaxSeries: 100000})
	if err := p.ConsumeLogs(context.Background(), logLogs()); err != nil {
		t.Fatal(err)
	}
	rl := cap.last.ResourceLogs().At(0)
	lrs := rl.ScopeLogs().At(0).LogRecords()
	if lrs.Len() != 2 {
		t.Fatalf("forwarded %d log records, want 2", lrs.Len())
	}
	for i := 0; i < lrs.Len(); i++ {
		if _, ok := lrs.At(i).Attributes().Get("plausibility.confidence"); !ok {
			t.Fatalf("log %d missing plausibility.confidence", i)
		}
	}
}

func TestOverCapSecondSeriesForwarded(t *testing.T) {
	p, cap := mustCreateMetrics(t, &Config{MaxSeries: 1})
	if err := p.ConsumeMetrics(context.Background(), gaugeMetrics("a", []float64{1.0}, "one")); err != nil {
		t.Fatal(err)
	}
	if err := p.ConsumeMetrics(context.Background(), gaugeMetrics("a", []float64{1.0}, "two")); err != nil {
		t.Fatal(err)
	}
	pts := allGaugePoints(cap.last)
	if len(pts) != 1 {
		t.Fatalf("forwarded %d points in second batch, want 1", len(pts))
	}
	if got := intAttr(t, pts[0].Attributes(), "plausibility.flags"); got&1024 == 0 {
		t.Fatalf("second series flags = %d, want UNCHECKED", got)
	}
}
