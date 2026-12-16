package plausibilityprocessor

import (
	"context"
	"sort"
	"strings"
	"sync"
	"time"

	"go.opentelemetry.io/collector/pdata/pcommon"
	"go.uber.org/zap"

	"plausibility/go/core"
)

// OTLP attribute names (ADR 2, SPEC.md 11).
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
	AttrFirstArrivalNs   = "plausibility.first_arrival_ns"
	AttrLastArrivalNs    = "plausibility.last_arrival_ns"
	AttrVerdict          = "plausibility.verdict"
	attrPrefix           = "plausibility."
)

// putVerdict writes a record's verdict as attributes. Records standing for more than
// one sample, and missing records, also carry their kind and summary values.
func putVerdict(m pcommon.Map, r *core.Record, wire bool) {
	v := &r.Verdict
	m.PutInt(AttrConfidence, int64(v.Confidence))
	m.PutInt(AttrFlags, int64(v.Flags))
	m.PutStr(AttrAction, v.Action.String())
	m.PutInt(AttrSuppressed, int64(v.Suppressed))
	m.PutInt(AttrLagMs, int64(v.LagMs))
	m.PutStr(AttrRung, v.Rung.String())
	m.PutInt(AttrThresholdVersion, int64(v.ThresholdVersion))
	if r.Kind != core.KindSample {
		m.PutStr(AttrKind, r.Kind.String())
		m.PutInt(AttrCount, int64(r.Count))
		m.PutDouble(AttrSum, r.Sum)
		m.PutDouble(AttrMin, r.Min)
		m.PutDouble(AttrMax, r.Max)
		m.PutInt(AttrFirstArrivalNs, r.TFirstNs)
		m.PutInt(AttrLastArrivalNs, r.TLastNs)
	}
	if wire {
		b := v.Bytes()
		m.PutEmptyBytes(AttrVerdict).FromRaw(b[:])
	}
}

// uncheckedRecord is the fail-open verdict used when the core cannot judge a sample.
func uncheckedRecord(version uint16, penalties *[12]uint8) core.Record {
	return core.Record{Kind: core.KindSample, Verdict: core.Verdict{
		Confidence: core.Confidence(core.FlagUnchecked, penalties), Action: core.ActionAnnotate,
		Flags: core.FlagUnchecked, FormatVersion: core.FormatVersion, Rung: core.RungPass, ThresholdVersion: version,
	}}
}

func stripPlausibility(m pcommon.Map) {
	m.RemoveIf(func(k string, _ pcommon.Value) bool { return strings.HasPrefix(k, attrPrefix) })
}

// SeriesName is the series identity of an OTLP stream (SPEC.md 11.2): the name alone
// if there are no identifying attributes, else name{k=v,...} over the resource and
// point attributes (the point wins on a clash), sorted by key, plausibility.*
// excluded. The series id is its FNV-1a hash.
func SeriesName(name string, attrSets ...pcommon.Map) string {
	kv := map[string]string{}
	for _, m := range attrSets {
		m.Range(func(k string, v pcommon.Value) bool {
			if !strings.HasPrefix(k, attrPrefix) {
				kv[k] = v.AsString()
			}
			return true
		})
	}
	if len(kv) == 0 {
		return name
	}
	keys := make([]string, 0, len(kv))
	for k := range kv {
		keys = append(keys, k)
	}
	sort.Strings(keys)
	var b strings.Builder
	b.WriteString(name)
	b.WriteByte('{')
	for i, k := range keys {
		if i > 0 {
			b.WriteByte(',')
		}
		b.WriteString(k)
		b.WriteByte('=')
		b.WriteString(kv[k])
	}
	b.WriteByte('}')
	return b.String()
}

// engine owns one core.Filter and serialises access to it. Templates remember enough
// of each series' OTLP context to emit records that close later (runs, summaries,
// missing) as new data points or log records.
type engine[T any] struct {
	mu        sync.Mutex
	cfg       *Config
	logger    *zap.Logger
	table     core.ThresholdTable
	f         *core.Filter
	templates map[uint64]T
	recs      []core.Record
	sink      core.Sink
	now       func() int64

	// emit sends records that closed outside a batch (ticker, shutdown).
	emit func(ctx context.Context, recs []core.Record, tpls []T)

	stop chan struct{}
	done chan struct{}

	// testHook runs before every Observe (tests inject panics with it).
	testHook func(*core.Sample)
}

func newEngine[T any](cfg *Config, logger *zap.Logger) *engine[T] {
	if logger == nil {
		logger = zap.NewNop()
	}
	e := &engine[T]{cfg: cfg, logger: logger, table: cfg.table(), now: func() int64 { return time.Now().UnixNano() }}
	e.sink = core.SinkFunc(func(r *core.Record) { e.recs = append(e.recs, *r) })
	e.reset()
	return e
}

func (e *engine[T]) reset() {
	e.f = core.NewFilter(e.table, e.cfg.MaxSeries)
	e.templates = make(map[uint64]T)
}

// ensure registers a series on first sight; mk builds its template. Over the cap the
// series stays unregistered and the core fails open (UNCHECKED).
func (e *engine[T]) ensure(id uint64, cfg func() core.SeriesConfig, mk func() T) {
	if e.f.Contains(id) {
		return
	}
	if e.f.Register(id, cfg()) {
		e.templates[id] = mk()
	}
}

// observe runs the core on one sample. A panic in the core is recovered (ADR 7): the
// filter is rebuilt and ok is false, so the caller passes the data with UNCHECKED.
func (e *engine[T]) observe(s *core.Sample) (recs []core.Record, ok bool) {
	defer func() {
		if r := recover(); r != nil {
			e.logger.Error("plausibility core panicked; state reset, data passed UNCHECKED", zap.Any("panic", r))
			e.reset()
			recs, ok = nil, false
		}
	}()
	e.recs = e.recs[:0]
	if e.testHook != nil {
		e.testHook(s)
	}
	e.f.Observe(s, e.sink)
	return e.recs, true
}

func (e *engine[T]) guarded(fn func()) (ok bool) {
	defer func() {
		if r := recover(); r != nil {
			e.logger.Error("plausibility core panicked; state reset", zap.Any("panic", r))
			e.reset()
			ok = false
		}
	}()
	e.recs = e.recs[:0]
	fn()
	return true
}

// tick advances the staleness timer; returned records are copies.
func (e *engine[T]) tickLocked(now int64) []core.Record {
	if !e.guarded(func() { e.f.Tick(now, e.sink) }) {
		return nil
	}
	return append([]core.Record(nil), e.recs...)
}

func (e *engine[T]) flushLocked() []core.Record {
	if !e.guarded(func() { e.f.Flush(e.sink) }) {
		return nil
	}
	return append([]core.Record(nil), e.recs...)
}

// templatesFor pairs records with their series templates, dropping records of series
// without one (never expected: only tracked series produce aggregates or missing).
func (e *engine[T]) templatesFor(recs []core.Record, keep func(*core.Record) bool) ([]core.Record, []T) {
	outR := recs[:0:0]
	var outT []T
	for i := range recs {
		t, ok := e.templates[recs[i].Series]
		if !ok || (keep != nil && !keep(&recs[i])) {
			continue
		}
		outR = append(outR, recs[i])
		outT = append(outT, t)
	}
	return outR, outT
}

// Tick advances stream time to now and emits whatever closes. The background ticker
// calls it; tests call it directly with stream time.
func (e *engine[T]) Tick(ctx context.Context, now int64, keep func(*core.Record) bool) {
	e.mu.Lock()
	recs, tpls := e.templatesFor(e.tickLocked(now), keep)
	e.mu.Unlock()
	if len(recs) > 0 {
		e.emit(ctx, recs, tpls)
	}
}

func (e *engine[T]) start(keep func(*core.Record) bool) {
	if e.cfg.TickInterval <= 0 {
		return
	}
	e.stop = make(chan struct{})
	e.done = make(chan struct{})
	go func() {
		defer close(e.done)
		t := time.NewTicker(e.cfg.TickInterval)
		defer t.Stop()
		for {
			select {
			case <-e.stop:
				return
			case <-t.C:
				e.Tick(context.Background(), e.now(), keep)
			}
		}
	}()
}

// shutdown stops the ticker and flushes every pending aggregate downstream.
func (e *engine[T]) shutdown(ctx context.Context) {
	if e.stop != nil {
		close(e.stop)
		<-e.done
		e.stop = nil
	}
	e.mu.Lock()
	recs, tpls := e.templatesFor(e.flushLocked(), nil)
	e.mu.Unlock()
	if len(recs) > 0 {
		e.emit(ctx, recs, tpls)
	}
}

// Stats exposes the core counters.
func (e *engine[T]) Stats() core.Stats {
	e.mu.Lock()
	defer e.mu.Unlock()
	return e.f.Stats()
}
