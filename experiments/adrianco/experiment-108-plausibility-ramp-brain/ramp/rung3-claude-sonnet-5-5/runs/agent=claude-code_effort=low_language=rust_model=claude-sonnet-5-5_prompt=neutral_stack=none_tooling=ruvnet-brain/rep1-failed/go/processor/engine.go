package plausibilityprocessor

import (
	"hash/fnv"
	"sort"
	"strings"
	"sync"
	"time"

	"go.opentelemetry.io/collector/pdata/pcommon"

	"plausibility/core"
)

// Attribute names (ADR 2).
const (
	AttrConfidence = "plausibility.confidence"
	AttrFlags      = "plausibility.flags"
	AttrAction     = "plausibility.action"
	AttrSuppressed = "plausibility.suppressed"
	AttrLagMs      = "plausibility.lag_ms"
	AttrRung       = "plausibility.rung"
	AttrThreshold  = "plausibility.threshold_version"
)

var actionNames = [...]string{"pass", "annotate", "dedup", "summarise", "sample"}
var rungNames = [...]string{"pass", "dedup", "summarise", "sample"}

// engine serialises access to the core (the core is single-threaded) and
// fails open: a panic in the core marks data UNCHECKED instead of dropping it.
type engine struct {
	mu    sync.Mutex
	cfg   *Config
	core  *core.Core
	now   func() time.Time
	known map[uint64]bool
}

func newEngine(cfg *Config, now func() time.Time) *engine {
	if now == nil {
		now = time.Now
	}
	return &engine{cfg: cfg, core: core.New(cfg.coreConfig()), now: now, known: map[uint64]bool{}}
}

func seriesID(parts ...string) uint64 {
	h := fnv.New64a()
	for _, p := range parts {
		h.Write([]byte(p))
		h.Write([]byte{0})
	}
	return h.Sum64()
}

func attrKey(m pcommon.Map) string {
	var kv []string
	m.Range(func(k string, v pcommon.Value) bool {
		kv = append(kv, k+"="+v.AsString())
		return true
	})
	sort.Strings(kv)
	return strings.Join(kv, ",")
}

func (e *engine) isMonotonic(name string) bool {
	for _, s := range e.cfg.MonotonicSuffixes {
		if strings.HasSuffix(name, s) {
			return true
		}
	}
	return false
}

// observed is the outcome for one input sample.
type observed struct {
	immediate *core.Record  // verdict for the sample itself, if it was emitted
	extras    []core.Record // flushed runs/summaries, missing records
}

// observe runs one sample through the core. Panics fail open.
func (e *engine) observe(id uint64, monotonic bool, s core.Sample) (out observed, failedOpen bool) {
	defer func() {
		if r := recover(); r != nil {
			failedOpen = true
		}
	}()
	if !e.known[id] {
		c := e.cfg.coreConfig().DefaultSeries
		c.Monotonic = monotonic
		if e.core.Configure(id, c) {
			e.known[id] = true
		}
	}
	e.core.Observe(&s, func(r *core.Record) {
		if r.Kind == core.KindSample && r.Series == s.Series && r.T1 == s.T && r.A == s.A && out.immediate == nil {
			c := *r
			out.immediate = &c
			return
		}
		out.extras = append(out.extras, *r)
	})
	return out, false
}

func (e *engine) tick() (extras []core.Record) {
	defer func() { _ = recover() }()
	e.core.Tick(e.now().UnixNano(), func(r *core.Record) { extras = append(extras, *r) })
	return extras
}

func setVerdict(m pcommon.Map, v core.Verdict) {
	m.PutInt(AttrConfidence, int64(v.Confidence))
	m.PutInt(AttrFlags, int64(v.Flags))
	a := "pass"
	if int(v.Action) < len(actionNames) {
		a = actionNames[v.Action]
	}
	m.PutStr(AttrAction, a)
	m.PutInt(AttrSuppressed, int64(v.Suppressed))
	m.PutInt(AttrLagMs, int64(v.LagMs))
	m.PutStr(AttrRung, rungNames[int(v.Rung)&3])
	m.PutInt(AttrThreshold, int64(v.ThresholdVersion))
}

func setUnchecked(m pcommon.Map) {
	setVerdict(m, core.Verdict{Confidence: core.Confidence(core.FUnchecked), Action: core.AAnnotate, Flags: core.FUnchecked,
		FormatVersion: core.FormatVersion})
}
