// Package processor adapts the native core to Collector-shaped telemetry
// records without coupling the hot path to Collector SDK dependencies.
package processor

import "plausibility/core"

type Record struct { Input core.Input; Attributes map[string]any }
type Processor struct { Core *core.Core }
func New(cfg core.Config) *Processor { return &Processor{Core: core.New(cfg)} }
func (p *Processor) Process(r *Record) (err error) {
    defer func() { if recover() != nil { if r.Attributes == nil { r.Attributes = map[string]any{} }; r.Attributes["plausibility.flags"] = int(core.Unchecked); r.Attributes["plausibility.confidence"] = 0; err = nil } }()
    v := p.Core.Observe(r.Input)
    if r.Attributes == nil { r.Attributes = make(map[string]any, 7) }
    r.Attributes["plausibility.confidence"] = int(v.Confidence)
    r.Attributes["plausibility.flags"] = int(v.Flags)
    r.Attributes["plausibility.action"] = actionName(v.Action)
    r.Attributes["plausibility.suppressed"] = int(v.Suppressed)
    r.Attributes["plausibility.lag_ms"] = int(v.LagMS)
    r.Attributes["plausibility.rung"] = int(v.Rung)
    r.Attributes["plausibility.threshold_version"] = int(v.ThresholdVersion)
    return nil
}
func actionName(a core.Action) string { switch a { case core.Annotate: return "annotate"; case core.Dedup: return "dedup"; case core.Summarise: return "summarise"; case core.SampleAction: return "sample"; default: return "pass" } }
