package processor

import (
 "testing"
 "plausibility/core"
)
func TestAddsVerdictAttributes(t *testing.T) {
 p := New(core.DefaultConfig()); r := &Record{Input: core.Input{SeriesID: 1}}
 if err := p.Process(r); err != nil { t.Fatal(err) }
 for _, k := range []string{"plausibility.confidence","plausibility.flags","plausibility.action","plausibility.suppressed","plausibility.lag_ms","plausibility.rung","plausibility.threshold_version"} { if _, ok := r.Attributes[k]; !ok { t.Fatalf("missing %s", k) } }
}
