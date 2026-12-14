// Package processor provides the Collector-facing batch adapter. The concrete
// OpenTelemetry Collector factory is kept in a thin integration module so core
// stays dependency-free.
package processor

import "plausibility/go/core"

type Point struct {
	Input   core.Sample
	Verdict core.Verdict
}
type Processor struct{ Core *core.Core }

func (p *Processor) Process(batch []core.Sample) []Point {
	out := make([]Point, 0, len(batch))
	for _, s := range batch {
		out = append(out, Point{Input: s, Verdict: p.Core.Observe(s)})
	}
	return out
}
