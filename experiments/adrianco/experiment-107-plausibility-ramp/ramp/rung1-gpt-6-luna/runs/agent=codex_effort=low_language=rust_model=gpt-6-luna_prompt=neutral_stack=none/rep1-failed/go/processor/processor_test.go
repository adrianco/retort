package processor

import (
	"plausibility/go/core"
	"testing"
)

func TestBatchAdapter(t *testing.T) {
	p := Processor{Core: core.New(core.DefaultConfig(), 2)}
	out := p.Process([]core.Sample{{SeriesID: 1, Value: 4}})
	if len(out) != 1 || out[0].Verdict.FormatVersion != 1 {
		t.Fatal(out)
	}
}
