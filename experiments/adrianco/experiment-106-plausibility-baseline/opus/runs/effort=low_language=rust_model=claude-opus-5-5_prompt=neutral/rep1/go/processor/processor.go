// Package processor wraps go/core as the `plausibility` processor (ADR 3).
//
// It is written against a minimal OTLP-shaped data model defined here, so the
// module has no external dependencies and builds offline. Adapting it to the
// Collector's pdata types is a mechanical mapping of NumberDataPoint and
// LogRecord (see README "Collector integration"); that adapter and an `ocb`
// build are not part of this repository.
package processor

import (
	"math"
	"sort"
	"strings"
	"sync"

	"plausibility/core"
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

// NumberDataPoint is an OTLP gauge or sum data point.
type NumberDataPoint struct {
	Metric           string
	Attributes       map[string]any
	TimeUnixNano     int64 // event time
	ObservedUnixNano int64 // arrival time at this processor
	Value            float64
	Seq              *uint64
}

// LogRecord is an OTLP log record.
type LogRecord struct {
	Body             string
	Attributes       map[string]any
	TimeUnixNano     int64
	ObservedUnixNano int64
}

type Config struct {
	MaxSeries int
	Table     core.Table
}

type seriesInfo struct {
	metric string
	attrs  map[string]any
	isLog  bool
}

// Processor is safe for concurrent use; the core is driven under a mutex.
type Processor struct {
	mu       sync.Mutex
	f        *core.Filter
	names    map[uint64]seriesInfo
	panics   uint64
	maxNames int
	// testHook, if set, runs before each observation (used to test panic recovery).
	testHook func()
}

func New(cfg Config) *Processor {
	if cfg.MaxSeries <= 0 {
		cfg.MaxSeries = 100_000
	}
	return &Processor{f: core.New(cfg.MaxSeries, cfg.Table), names: map[uint64]seriesInfo{}, maxNames: cfg.MaxSeries}
}

func fnv(s string, h uint64) uint64 {
	for i := 0; i < len(s); i++ {
		h = (h ^ uint64(s[i])) * 0x100000001b3
	}
	return h
}

// SeriesID hashes a metric name and its sorted attributes (FNV-1a 64).
func SeriesID(metric string, attrs map[string]any) uint64 {
	h := fnv(metric, 0xcbf29ce484222325)
	keys := make([]string, 0, len(attrs))
	for k := range attrs {
		if !strings.HasPrefix(k, "plausibility.") {
			keys = append(keys, k)
		}
	}
	sort.Strings(keys)
	for _, k := range keys {
		h = fnv("\x00"+k+"="+toString(attrs[k]), h)
	}
	return h
}

func toString(v any) string {
	switch x := v.(type) {
	case string:
		return x
	case int:
		return itoa(int64(x))
	case int64:
		return itoa(x)
	case bool:
		if x {
			return "true"
		}
		return "false"
	}
	return "?"
}

func itoa(v int64) string {
	if v == 0 {
		return "0"
	}
	neg := v < 0
	var b [24]byte
	i := len(b)
	for v != 0 {
		d := v % 10
		if d < 0 {
			d = -d
		}
		i--
		b[i] = byte('0' + d)
		v /= 10
	}
	if neg {
		i--
		b[i] = '-'
	}
	return string(b[i:])
}

// Template reduces a log body to its template: tokens containing digits become <*>.
func Template(body string) string {
	toks := strings.Fields(body)
	for i, t := range toks {
		if strings.ContainsAny(t, "0123456789") {
			toks[i] = "<*>"
		}
	}
	return strings.Join(toks, " ")
}

func verdictAttrs(base map[string]any, r *core.Record) map[string]any {
	m := make(map[string]any, len(base)+12)
	for k, v := range base {
		m[k] = v
	}
	v := r.Verdict
	m[AttrConfidence] = int64(v.Confidence)
	m[AttrFlags] = int64(v.Flags)
	m[AttrAction] = v.Action.String()
	m[AttrSuppressed] = int64(v.Suppressed)
	m[AttrLagMs] = int64(v.LagMs)
	m[AttrRung] = v.Rung.String()
	m[AttrThresholdVersion] = int64(v.ThresholdVersion)
	m[AttrKind] = r.Kind.String()
	if r.Kind == core.KindRun || r.Kind == core.KindSummary || v.Rung == core.RungSample {
		m[AttrCount] = int64(r.Count)
		m[AttrSum] = r.Sum
		m[AttrMin] = r.Min
		m[AttrMax] = r.Max
	}
	return m
}

func (p *Processor) remember(id uint64, info seriesInfo) {
	if _, ok := p.names[id]; !ok && len(p.names) < p.maxNames {
		p.names[id] = info
	}
}

func (p *Processor) toPoint(r *core.Record) NumberDataPoint {
	info := p.names[r.Series]
	return NumberDataPoint{
		Metric: info.metric, Attributes: verdictAttrs(info.attrs, r),
		TimeUnixNano: r.LastNs, ObservedUnixNano: r.LastNs, Value: r.Last,
	}
}

func (p *Processor) toLog(r *core.Record) LogRecord {
	info := p.names[r.Series]
	return LogRecord{Body: info.metric, Attributes: verdictAttrs(info.attrs, r), TimeUnixNano: r.LastNs, ObservedUnixNano: r.LastNs}
}

func uncheckedRecord(series uint64, t int64, v float64) core.Record {
	flags := core.Unchecked
	return core.Record{
		Kind: core.KindSample, Series: series, FirstNs: t, LastNs: t, Count: 1, Sum: v, Min: v, Max: v, Last: v,
		Verdict: core.Verdict{Confidence: core.Confidence(flags), Action: core.ActionAnnotate, Flags: flags, FormatVersion: core.FormatVersion},
	}
}

// ConsumeMetrics judges each point and returns the points to forward:
// one per pass-rung sample, plus runs, summaries and missing reports.
// On a panic inside the core it fails open: the remaining input points
// pass with UNCHECKED (ADR 7).
func (p *Processor) ConsumeMetrics(in []NumberDataPoint) (out []NumberDataPoint) {
	p.mu.Lock()
	defer p.mu.Unlock()
	sink := func(r *core.Record) {
		if p.names[r.Series].isLog {
			return
		}
		out = append(out, p.toPoint(r))
	}
	i := 0
	defer func() {
		if e := recover(); e != nil {
			p.panics++
			for ; i < len(in); i++ {
				d := in[i]
				r := uncheckedRecord(0, d.ObservedUnixNano, d.Value)
				d.Attributes = verdictAttrs(d.Attributes, &r)
				out = append(out, d)
			}
		}
	}()
	for ; i < len(in); i++ {
		d := &in[i]
		id := SeriesID(d.Metric, d.Attributes)
		p.remember(id, seriesInfo{metric: d.Metric, attrs: d.Attributes})
		s := core.Sample{Series: id, EventNs: d.TimeUnixNano, ArrivalNs: d.ObservedUnixNano, Value: d.Value}
		if d.Seq != nil {
			s.HasSeq, s.Seq = true, *d.Seq
		}
		if p.testHook != nil {
			p.testHook()
		}
		p.f.Observe(&s, sink)
	}
	return out
}

// ConsumeLogs collapses logs by template fingerprint: each template is a
// series whose samples have value 1, so floods climb the spike ladder and
// come out as runs with exact counts.
func (p *Processor) ConsumeLogs(in []LogRecord) (out []LogRecord) {
	p.mu.Lock()
	defer p.mu.Unlock()
	sink := func(r *core.Record) {
		if !p.names[r.Series].isLog {
			return
		}
		out = append(out, p.toLog(r))
	}
	i := 0
	defer func() {
		if e := recover(); e != nil {
			p.panics++
			for ; i < len(in); i++ {
				l := in[i]
				r := uncheckedRecord(0, l.ObservedUnixNano, 1)
				l.Attributes = verdictAttrs(l.Attributes, &r)
				out = append(out, l)
			}
		}
	}()
	for ; i < len(in); i++ {
		l := &in[i]
		tpl := Template(l.Body)
		id := SeriesID("log:"+tpl, nil)
		p.remember(id, seriesInfo{metric: tpl, attrs: map[string]any{}, isLog: true})
		s := core.Sample{Series: id, EventNs: l.TimeUnixNano, ArrivalNs: l.ObservedUnixNano, Value: 1}
		if p.testHook != nil {
			p.testHook()
		}
		p.f.Observe(&s, sink)
	}
	return out
}

// Tick advances time; returns finished summaries and missing-update reports.
func (p *Processor) Tick(nowNs int64) ([]NumberDataPoint, []LogRecord) {
	p.mu.Lock()
	defer p.mu.Unlock()
	var pts []NumberDataPoint
	var logs []LogRecord
	p.f.Tick(nowNs, func(r *core.Record) {
		if p.names[r.Series].isLog {
			logs = append(logs, p.toLog(r))
		} else {
			pts = append(pts, p.toPoint(r))
		}
	})
	return pts, logs
}

// Shutdown flushes pending aggregates.
func (p *Processor) Shutdown() ([]NumberDataPoint, []LogRecord) {
	p.mu.Lock()
	defer p.mu.Unlock()
	var pts []NumberDataPoint
	var logs []LogRecord
	p.f.Flush(func(r *core.Record) {
		if p.names[r.Series].isLog {
			logs = append(logs, p.toLog(r))
		} else {
			pts = append(pts, p.toPoint(r))
		}
	})
	return pts, logs
}

// SetTable swaps the threshold table (published by the cold path).
func (p *Processor) SetTable(t core.Table) {
	n := t.Normalise()
	p.mu.Lock()
	p.f.SetTable(&n)
	p.mu.Unlock()
}

// SelfMetrics reports the processor's own health as ordinary points (ADR 7).
func (p *Processor) SelfMetrics(nowNs int64) []NumberDataPoint {
	p.mu.Lock()
	defer p.mu.Unlock()
	s := p.f.Stats()
	mk := func(name string, v uint64) NumberDataPoint {
		return NumberDataPoint{Metric: name, Attributes: map[string]any{}, TimeUnixNano: nowNs, ObservedUnixNano: nowNs, Value: float64(v)}
	}
	return []NumberDataPoint{
		mk("plausibility.filter.heartbeat", 1),
		mk("plausibility.filter.samples_in", s.SamplesIn),
		mk("plausibility.filter.records_out", s.RecordsOut),
		mk("plausibility.filter.active_series", s.ActiveSeries),
		mk("plausibility.filter.overflow_series", s.OverflowSeries),
		mk("plausibility.filter.suppressed", s.Suppressed),
		mk("plausibility.filter.panics", p.panics),
	}
}

var _ = math.NaN
