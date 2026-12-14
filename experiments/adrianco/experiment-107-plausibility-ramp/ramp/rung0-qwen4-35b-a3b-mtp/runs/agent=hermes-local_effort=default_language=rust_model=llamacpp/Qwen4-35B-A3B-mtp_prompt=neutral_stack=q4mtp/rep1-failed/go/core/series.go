// Per-series state and the bounded, deterministic series table
// (SPEC.md §6; ADR 7).
//
// Native Go port of plausibility-core/src/series.rs. Fixed-capacity
// open-addressing table sized at construction. Slot placement uses the
// SplitMix64 finaliser (SPEC.md §6.2) with linear probing; iteration order is
// ascending slot index, which is part of the observable contract (tick and
// flush emit in that order, and the golden corpus depends on it).

package core

import "math"

// SketchBuckets is the summary sketch size (SPEC.md §5.5).
const SketchBuckets = 64

// RunState is an open dedup run (SPEC.md §5.3).
type RunState struct {
	ValueBits      uint64
	Count          uint32
	FirstEventNs   int64
	LastEventNs    int64
	FirstArrivalNs int64
	LastArrivalNs  int64
	Flags          uint16
	LastLagMs      uint32
}

// SummaryState is an open window summary (SPEC.md §5.4).
type SummaryState struct {
	Count          uint32
	Sum            float64
	Min            float64
	Max            float64
	Last           float64
	FirstArrivalNs int64
	LastArrivalNs  int64
	WindowStartNs  int64
	WindowEndNs    int64
	Flags          uint16
	LastLagMs      uint32
	Sketch         [SketchBuckets]uint32
}

// NewSummaryState opens a summary for [windowStartNs, windowEndNs).
func NewSummaryState(windowStartNs, windowEndNs int64) SummaryState {
	return SummaryState{
		Count:          0,
		Sum:            0,
		Min:            math.Inf(1),
		Max:            math.Inf(-1),
		Last:           0,
		FirstArrivalNs: NoTime,
		LastArrivalNs:  NoTime,
		WindowStartNs:  windowStartNs,
		WindowEndNs:    windowEndNs,
		Flags:          0,
		LastLagMs:      0,
	}
}

// SeriesState is the fixed per-series state (SPEC.md §6.1). No heap growth.
type SeriesState struct {
	WindowIndex       int64
	WindowCount       uint32
	Rung              uint8
	SampleCounter     uint64
	PendingSuppressed uint32
	LastEventTimeNs   int64
	LastArrivalNs     int64
	SeqSeen           bool
	LastSeq           uint64
	HasValue          bool
	LastValue         float64
	IntervalEwmaNs    int64
	DeadlineNs        int64
	OpenRun           *RunState
	OpenSummary       *SummaryState
	Initialised       bool
}

func newSeriesState() SeriesState {
	return SeriesState{
		WindowIndex:       NoTime,
		WindowCount:       0,
		Rung:              0,
		SampleCounter:     0,
		PendingSuppressed: 0,
		LastEventTimeNs:   NoTime,
		LastArrivalNs:     NoTime,
		DeadlineNs:        NoTime,
	}
}

// SplitMix64Final is the slot hash (SPEC.md §6.2), identical in go/core,
// plausibility-core and plausibility-spec. Go's uint64 arithmetic wraps
// exactly like Rust's wrapping_mul / wrapping_add.
func SplitMix64Final(x uint64) uint64 {
	z := x + 0x9E3779B97F4A7C15
	z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9
	z = (z ^ (z >> 27)) * 0x94D049BB133111EB
	return z ^ (z >> 31)
}

// Slot is one table cell.
type Slot struct {
	Occupied bool
	SeriesID uint64
	State    SeriesState
}

// LookupKind is the outcome of a lookup-or-insert (SPEC.md §6.2, §6.3).
type LookupKind int

const (
	// LookupFound: the series was already present.
	LookupFound LookupKind = iota
	// LookupInserted: fresh state was inserted at Index.
	LookupInserted
	// LookupRejected: the table is full; the sample passes through UNCHECKED
	// (ADR 7).
	LookupRejected
)

// Lookup carries the kind and (for found/inserted) the slot index.
type Lookup struct {
	Kind  LookupKind
	Index int
}

// SeriesTable is the bounded open-addressing series table (SPEC.md §6.2).
type SeriesTable struct {
	Slots     []Slot
	Len       int
	MaxSeries int
}

// NewSeriesTable allocates the fixed-capacity table.
func NewSeriesTable(maxSeries int) *SeriesTable {
	slots := make([]Slot, maxSeries)
	for i := range slots {
		slots[i] = Slot{Occupied: false, State: newSeriesState()}
	}
	return &SeriesTable{Slots: slots, Len: 0, MaxSeries: maxSeries}
}

func (t *SeriesTable) startSlot(seriesID uint64) int {
	if len(t.Slots) == 0 {
		return 0
	}
	return int(SplitMix64Final(seriesID) % uint64(len(t.Slots)))
}

// Find returns the slot index holding seriesID, or (-1, false).
func (t *SeriesTable) Find(seriesID uint64) (int, bool) {
	if len(t.Slots) == 0 {
		return -1, false
	}
	i := t.startSlot(seriesID)
	for n := 0; n < len(t.Slots); n++ {
		slot := &t.Slots[i]
		if !slot.Occupied {
			return -1, false
		}
		if slot.SeriesID == seriesID {
			return i, true
		}
		i = (i + 1) % len(t.Slots)
	}
	return -1, false
}

// GetOrInsert looks up seriesID, inserting fresh state (with initEwma) if
// absent and space allows. Returns LookupRejected when the table is full.
func (t *SeriesTable) GetOrInsert(seriesID uint64, initEwma int64) Lookup {
	if idx, ok := t.Find(seriesID); ok {
		return Lookup{Kind: LookupFound, Index: idx}
	}
	if len(t.Slots) == 0 || t.Len >= t.MaxSeries {
		return Lookup{Kind: LookupRejected}
	}
	i := t.startSlot(seriesID)
	for n := 0; n < len(t.Slots); n++ {
		if !t.Slots[i].Occupied {
			t.Slots[i].Occupied = true
			t.Slots[i].SeriesID = seriesID
			st := newSeriesState()
			st.IntervalEwmaNs = initEwma
			t.Slots[i].State = st
			t.Len++
			return Lookup{Kind: LookupInserted, Index: i}
		}
		i = (i + 1) % len(t.Slots)
	}
	return Lookup{Kind: LookupRejected}
}

// SketchBucket is the bucket index for the summary sketch (SPEC.md §5.5).
// ok is false for NaN. sign*32 + top5(magnitude), +0 -> 0, -0 -> 32.
func SketchBucket(x float64) (int, bool) {
	if math.IsNaN(x) {
		return 0, false
	}
	bits := math.Float64bits(x)
	sign := bits >> 63
	mag := bits & 0x7FFFFFFFFFFFFFFF
	top5 := mag >> 58 // 0..=31
	return int(sign*32 + top5), true
}
