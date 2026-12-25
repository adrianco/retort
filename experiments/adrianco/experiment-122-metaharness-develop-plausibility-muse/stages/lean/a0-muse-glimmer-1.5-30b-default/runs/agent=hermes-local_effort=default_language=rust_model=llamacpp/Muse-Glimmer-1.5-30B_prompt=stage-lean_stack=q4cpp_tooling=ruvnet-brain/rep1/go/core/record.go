package core

type Sample struct {
	Series    uint64
	Seq       uint64
	EventNs   int64
	ArrivalNs int64
	Value     float64
}

type RecordKind string

const (
	KindSample  RecordKind = "sample"
	KindRun     RecordKind = "run"
	KindSummary RecordKind = "summary"
	KindDropped RecordKind = "dropped"
	KindMissing RecordKind = "missing"

	SampleKind  = KindSample
	RunKind     = KindRun
	SummaryKind = KindSummary
	DroppedKind = KindDropped
	MissingKind = KindMissing
)

func (k RecordKind) Name() string { return string(k) }

type Record struct {
	Kind           RecordKind
	Series         uint64
	FirstSeq       uint64
	LastSeq        uint64
	FirstEventNs   int64
	LastEventNs    int64
	FirstArrivalNs int64
	LastArrivalNs  int64
	Value          float64
	Count          uint64
	Sum            float64
	Min            float64
	Max            float64
	Sketch         Sketch
	Verdict        Verdict
}

type Sink func(r Record)
