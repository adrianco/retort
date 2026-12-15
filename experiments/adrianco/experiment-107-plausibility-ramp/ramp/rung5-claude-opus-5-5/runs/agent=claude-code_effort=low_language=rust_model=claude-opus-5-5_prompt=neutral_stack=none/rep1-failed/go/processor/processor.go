// Package processor is the plausibility OpenTelemetry Collector processor
// (ADR 3). Module downloads are unavailable in this build, so it is written
// against a minimal in-repo model of pdata metrics and logs with the same
// shape (resource/scope flattened to points), and the Collector's processor
// contract: ConsumeMetrics / ConsumeLogs passing data to the next consumer,
// never blocking, never dropping a sample without counting it, recovering
// from panics by passing data through with UNCHECKED (ADR 7).
package processor

import (
	"context"
	"fmt"
	"hash/fnv"
	"sort"
	"strings"
	"sync"
	"unicode"

	"github.com/plausibility/plausibility/go/core"
)

// Attribute keys (ADR 2).
const (
	AttrConfidence       = "plausibility.confidence"
	AttrFlags            = "plausibility.flags"
	AttrAction           = "plausibility.action"
	AttrSuppressed       = "plausibility.suppressed"
	AttrLagMs            = "plausibility.lag_ms"
	AttrRung             = "plausibility.rung"
	AttrThresholdVersion = "plausibility.threshold_version"
	AttrKind             = "plausibility.kind"
	AttrCount            = "plausibility.count"
	AttrSum              = "plausibility.sum"
	AttrMin              = "plausibility.min"
	AttrMax              = "plausibility.max"
)

// DataPoint is a number data point with its metric name and attributes.
type DataPoint struct {
	Metric     string
	Attributes map[string]any
	TimeUnixNs int64 // event time
	Value      float64
	Sequence   uint64
}

// Metrics is a batch of data points.
type Metrics struct{ Points []DataPoint }

// LogRecord is a log record.
type LogRecord struct {
	Body       string
	Attributes map[string]any
	TimeUnixNs int64
}

// Logs is a batch of log records.
type Logs struct{ Records []LogRecord }

// MetricsConsumer / LogsConsumer are the next stage in the pipeline.
type MetricsConsumer interface {
	ConsumeMetrics(context.Context, Metrics) error
}
type LogsConsumer interface {
	ConsumeLogs(context.Context, Logs) error
}

// Config of the processor.
type Config struct {
	Params core.Params
	// Per-metric configs keyed by metric name.
	Series map[string]core.SeriesConfig
}

// Processor wraps the Go hot path.
type Processor struct {
	mu       sync.Mutex
	f        *core.Filter
	cfg      Config
	now      func() int64
	metrics  MetricsConsumer
	logs     LogsConsumer
	keys     map[uint64]DataPoint // template for summaries, bounded by MaxSeries
	Panics   uint64
	observeF func(*core.Filter, *core.Sample, core.Sink) // test hook
}

// New creates a processor; now returns arrival time in ns.
func New(cfg Config, now func() int64, m MetricsConsumer, l LogsConsumer) *Processor {
	return &Processor{f: core.New(cfg.Params), cfg: cfg, now: now, metrics: m, logs: l, keys: map[uint64]DataPoint{},
		observeF: func(f *core.Filter, s *core.Sample, k core.Sink) { f.Observe(s, k) }}
}

// SeriesID hashes metric name and sorted attributes with FNV-1a 64.
func SeriesID(metric string, attrs map[string]any) uint64 {
	h := fnv.New64a()
	h.Write([]byte(metric))
	keys := make([]string, 0, len(attrs))
	for k := range attrs {
		if !strings.HasPrefix(k, "plausibility.") {
			keys = append(keys, k)
		}
	}
	sort.Strings(keys)
	for _, k := range keys {
		fmt.Fprintf(h, "\x00%s=%v", k, attrs[k])
	}
	return h.Sum64()
}

// Fingerprint maps a log body to a template key (digits masked), for dedup.
func Fingerprint(body string) string {
	f := strings.Fields(body)
	for i, t := range f {
		if strings.IndexFunc(t, unicode.IsDigit) >= 0 {
			f[i] = "<*>"
		}
	}
	return strings.Join(f, " ")
}

func annotate(dp *DataPoint, o *core.Output) {
	a := make(map[string]any, len(dp.Attributes)+12)
	for k, v := range dp.Attributes {
		a[k] = v
	}
	v := o.Verdict
	a[AttrConfidence] = int64(v.Confidence)
	a[AttrFlags] = int64(v.Flags)
	a[AttrAction] = v.Action.String()
	a[AttrSuppressed] = int64(v.Suppressed)
	a[AttrLagMs] = int64(v.LagMs)
	a[AttrRung] = v.Rung.String()
	a[AttrThresholdVersion] = int64(v.ThresholdVersion)
	a[AttrKind] = o.Kind.String()
	if o.Kind != core.KindSample {
		a[AttrCount] = int64(o.Count)
		a[AttrSum] = o.Sum
		a[AttrMin] = o.Min
		a[AttrMax] = o.Max
	}
	dp.Attributes = a
	dp.Value = o.Value
	dp.TimeUnixNs = o.TimeNs
}

func (p *Processor) cfgFor(metric string) core.SeriesConfig {
	if c, ok := p.cfg.Series[metric]; ok {
		return c
	}
	return p.cfg.Params.Default
}

func (p *Processor) emit(out *Metrics, o *core.Output) {
	tmpl, ok := p.keys[o.Series]
	if !ok {
		tmpl = DataPoint{Metric: "unknown", Attributes: map[string]any{}}
	}
	dp := tmpl
	annotate(&dp, o)
	out.Points = append(out.Points, dp)
}

func uncheckedPoint(dp DataPoint) DataPoint {
	o := core.Output{Kind: core.KindSample, Value: dp.Value, TimeNs: dp.TimeUnixNs,
		Verdict: core.Verdict{Confidence: core.Confidence(core.Unchecked), Action: core.ActAnnotate, Flags: core.Unchecked, FormatVersion: core.FormatVersion}}
	annotate(&dp, &o)
	return dp
}

func (p *Processor) process(md Metrics) (out Metrics) {
	arrival := p.now()
	done := 0
	defer func() {
		if r := recover(); r != nil {
			p.Panics++
			// Fail open: everything not yet judged passes with UNCHECKED.
			for _, dp := range md.Points[done:] {
				out.Points = append(out.Points, uncheckedPoint(dp))
			}
		}
	}()
	sink := func(o *core.Output) { p.emit(&out, o) }
	for i, dp := range md.Points {
		id := SeriesID(dp.Metric, dp.Attributes)
		if _, ok := p.keys[id]; !ok && len(p.keys) < int(p.cfg.Params.MaxSeries) {
			p.keys[id] = DataPoint{Metric: dp.Metric, Attributes: dp.Attributes}
			p.f.Configure(id, p.cfgFor(dp.Metric))
		}
		s := core.Sample{Series: id, EventNs: dp.TimeUnixNs, ArrivalNs: arrival, Seq: dp.Sequence, Value: dp.Value}
		if _, ok := p.keys[id]; !ok {
			// Beyond the cardinality cap the core passes it UNCHECKED; keep its identity.
			tmp := dp
			p.f.Observe(&s, func(o *core.Output) { annotate(&tmp, o); out.Points = append(out.Points, tmp) })
		} else {
			p.observeF(p.f, &s, sink)
		}
		done = i + 1
	}
	p.f.Tick(arrival, sink)
	return out
}

// ConsumeMetrics judges every point and forwards annotated points, runs and summaries.
func (p *Processor) ConsumeMetrics(ctx context.Context, md Metrics) error {
	p.mu.Lock()
	out := p.process(md)
	p.mu.Unlock()
	if p.metrics == nil {
		return nil
	}
	return p.metrics.ConsumeMetrics(ctx, out)
}

// ConsumeLogs treats each log template as a series of value 1, so floods
// of one template climb the ladder and collapse to counted runs.
func (p *Processor) ConsumeLogs(ctx context.Context, ld Logs) error {
	md := Metrics{}
	for _, r := range ld.Records {
		md.Points = append(md.Points, DataPoint{Metric: "log", Attributes: map[string]any{"template": Fingerprint(r.Body)}, TimeUnixNs: r.TimeUnixNs, Value: 1})
	}
	p.mu.Lock()
	out := p.process(md)
	p.mu.Unlock()
	if p.logs == nil {
		return nil
	}
	res := Logs{}
	for _, dp := range out.Points {
		res.Records = append(res.Records, LogRecord{Body: fmt.Sprint(dp.Attributes["template"]), Attributes: dp.Attributes, TimeUnixNs: dp.TimeUnixNs})
	}
	return p.logs.ConsumeLogs(ctx, res)
}

// Flush closes open aggregates (call on shutdown).
func (p *Processor) Flush(ctx context.Context) error {
	p.mu.Lock()
	out := Metrics{}
	p.f.Flush(p.now(), func(o *core.Output) { p.emit(&out, o) })
	p.mu.Unlock()
	if p.metrics == nil || len(out.Points) == 0 {
		return nil
	}
	return p.metrics.ConsumeMetrics(ctx, out)
}

// Health returns the processor's own signals (ADR 7 self-monitoring).
func (p *Processor) Health() map[string]int64 {
	p.mu.Lock()
	defer p.mu.Unlock()
	return map[string]int64{"plausibility.series": int64(p.f.SeriesCount()), "plausibility.overflow_series": int64(p.f.OverflowSeries()), "plausibility.panics": int64(p.Panics)}
}
