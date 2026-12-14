// Output records emitted by the hot path (SPEC.md §5, §8, §9).
//
// Native Go port of plausibility-core/src/record.rs. Go has no enum payloads,
// so Payload is a fixed-size struct carrying a Kind discriminator; only the
// fields relevant to the kind are meaningful.

package core

// RecordKind identifies the record shape.
type RecordKind int

const (
	RecordSample RecordKind = iota
	RecordRun
	RecordSummary
	RecordMissing
)

// Name is the corpus/OTLP name of the kind (SPEC.md §9.2).
func (k RecordKind) Name() string {
	switch k {
	case RecordSample:
		return "sample"
	case RecordRun:
		return "run"
	case RecordSummary:
		return "summary"
	case RecordMissing:
		return "missing"
	default:
		return "unknown"
	}
}

// Payload carries the record's evidence. Fixed-size: no heap per record.
type Payload struct {
	Kind RecordKind
	// Sample:
	Value         float64
	EventTimeNs   int64
	ArrivalTimeNs int64
	HasSeq        bool
	Seq           uint64
	// Run:
	Count          uint32
	FirstEventNs   int64
	LastEventNs    int64
	FirstArrivalNs int64
	LastArrivalNs  int64
	// Summary:
	Sum           float64
	Min           float64
	Max           float64
	Last          float64
	WindowStartNs int64
	WindowEndNs   int64
	Sketch        [SketchBuckets]uint32
	// Missing:
	DeadlineNs int64
}

// Record is a verdict plus a payload.
type Record struct {
	Kind     RecordKind
	SeriesID uint64
	Verdict  Verdict
	Payload  Payload
}
