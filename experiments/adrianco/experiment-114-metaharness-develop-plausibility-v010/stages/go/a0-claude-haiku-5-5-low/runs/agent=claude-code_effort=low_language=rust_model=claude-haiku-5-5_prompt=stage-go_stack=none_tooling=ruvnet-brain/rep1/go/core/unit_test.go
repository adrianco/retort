package core

import (
	"math"
	"testing"
)

const sec = int64(1_000_000_000)

// Verdict layout is the 16-byte record of SPEC 1.
func TestVerdictLayout(t *testing.T) {
	v := Verdict{Confidence: 1, Action: 2, Flags: 0x0801, Suppressed: 0x01020304,
		LagMs: 0x0A0B0C0D, FormatVersion: 1, Rung: 3, ThresholdVersion: 0x1234}
	want := [16]byte{1, 2, 0x01, 0x08, 0x04, 0x03, 0x02, 0x01, 0x0D, 0x0C, 0x0B, 0x0A, 1, 3, 0x34, 0x12}
	if got := v.Bytes(); got != want {
		t.Fatalf("bytes %x, want %x", got, want)
	}
	if VerdictFromBytes(want) != v {
		t.Fatal("round trip")
	}
}

// Confidence is 255 minus the saturating sum of the SPEC 3 penalties.
func TestConfidencePenalties(t *testing.T) {
	cases := map[uint16]uint8{
		0:                             255,
		FlagMissing:                   0,
		FlagOverflow:                  55,
		FlagOutOfOrder:                195,
		FlagOutOfOrder | FlagTooRapid: 165,
		FlagSummarised:                255,
		FlagCorrupt | FlagOverflow:    0,
	}
	for flags, want := range cases {
		if got := Confidence(flags); got != want {
			t.Fatalf("flags %#x: confidence %d, want %d", flags, got, want)
		}
	}
}

// Representative error is within 1/32 of a finite normal value (SPEC 5.6).
func TestSketchRepresentativeBound(t *testing.T) {
	for _, v := range []float64{1, 1.5, 3.14159, 1e-300, 7e250, -2.75, -1e10} {
		rep := ValueOf(KeyOf(v))
		if math.Abs(rep-v) > math.Abs(v)/32 {
			t.Fatalf("value %v represented as %v", v, rep)
		}
	}
}

func TestSketchCountsAndCapacity(t *testing.T) {
	var s Sketch
	for i := 0; i < 1000; i++ {
		s.Insert(float64(i%50) + 1)
	}
	s.Insert(math.NaN())
	s.Insert(math.Inf(1))
	if s.Count() != 1000 {
		t.Fatalf("count %d", s.Count())
	}
	if s.Len() > SketchCap {
		t.Fatalf("%d buckets, capacity %d", s.Len(), SketchCap)
	}
	// Spread across many octaves so the cap forces collapses; counts must stay exact.
	var w Sketch
	for e := 0; e < 30; e++ {
		w.Insert(math.Ldexp(1, e))
	}
	if w.Count() != 30 || w.Len() > SketchCap {
		t.Fatalf("collapsed sketch: count %d len %d", w.Count(), w.Len())
	}
	var m Sketch
	m.Merge(&s)
	if m.Count() != s.Count() {
		t.Fatal("merge changed the count")
	}
}

func TestSketchQuantileNearestRank(t *testing.T) {
	var s Sketch
	for _, v := range []float64{1, 2, 4, 8} {
		s.Insert(v)
	}
	lo, _ := s.Quantile(0)
	hi, _ := s.Quantile(1)
	if lo >= hi || math.Abs(lo-1) > 1.0/32 || math.Abs(hi-8) > 8.0/32 {
		t.Fatalf("quantiles %v %v", lo, hi)
	}
	var empty Sketch
	if _, ok := empty.Quantile(0.5); ok {
		t.Fatal("empty sketch has a quantile")
	}
}

func TestTableRejectsInvalidSpecs(t *testing.T) {
	d := DefaultSeriesConfig()
	cases := map[string]TableSpec{
		"duplicate series":  {Default: d, Series: []SeriesEntry{{ID: 1, Entry: Entry{Config: &d}}, {ID: 1, Entry: Entry{Config: &d}}}},
		"bad class":         {Default: d, Series: []SeriesEntry{{ID: 1, Entry: Entry{Class: 3}}}},
		"cold outside mask": {Default: d, ColdFlags: []ColdEntry{{ID: 1, Flags: FlagMissing}}},
		"duplicate cluster": {Default: d, Clusters: []ClusterEntry{{ID: 1, Cluster: 1}, {ID: 1, Cluster: 2}}},
	}
	for name, spec := range cases {
		if _, err := BuildTable(spec); err == nil {
			t.Fatalf("%s: accepted", name)
		}
	}
}

// A rejected table leaves the previous one in force (fail open, ADR 7).
func TestRejectedTableKeepsPrevious(t *testing.T) {
	f, _ := NewFilter(DefaultEngineConfig())
	if err := f.InstallTable(TableSpec{Version: 7, Default: DefaultSeriesConfig()}); err != nil {
		t.Fatal(err)
	}
	bad := DefaultSeriesConfig()
	bad.Budget = 0
	if err := f.InstallTable(TableSpec{Version: 9, Default: bad}); err == nil {
		t.Fatal("invalid table accepted")
	}
	if f.TableVersion() != 7 || f.Stats().TablesRejected != 1 {
		t.Fatalf("version %d, stats %+v", f.TableVersion(), f.Stats())
	}
}

func TestMissingAfterStaleness(t *testing.T) {
	f, _ := NewFilter(DefaultEngineConfig())
	var out SliceSink
	f.Observe(Sample{Series: 4, Seq: 1, EventNs: 0, ArrivalNs: sec, Value: 9}, &out)
	f.Tick(3*sec, &out) // deadline is arrival + 3 * 1s = 4s
	if len(out) != 1 {
		t.Fatalf("records before the deadline: %d", len(out))
	}
	f.Tick(4*sec, &out)
	r := out[len(out)-1]
	if r.Kind != KindMissing || r.TFirstNs != 4*sec || r.Value != 9 {
		t.Fatalf("record %+v", r)
	}
	if r.Verdict.Flags&FlagMissing == 0 || r.Verdict.Confidence != 0 {
		t.Fatalf("verdict %+v", r.Verdict)
	}
}

// Beyond max_series, samples pass unchecked and are counted (fail open, ADR 7).
func TestCapacityFailsOpen(t *testing.T) {
	e := DefaultEngineConfig()
	e.MaxSeries = 2
	f, _ := NewFilter(e)
	var out SliceSink
	for id := uint64(1); id <= 3; id++ {
		f.Observe(Sample{Series: id, Seq: 1, EventNs: sec, ArrivalNs: sec, Value: 1}, &out)
	}
	if f.Stats().PassthroughOverflow != 1 || f.LiveSeries() != 2 {
		t.Fatalf("stats %+v live %d", f.Stats(), f.LiveSeries())
	}
	last := out[len(out)-1]
	if last.Series != 3 || last.Verdict.Flags&FlagUnchecked == 0 {
		t.Fatalf("passthrough record %+v", last)
	}
}

// Sample accounting: records account for every accepted sample (SPEC 5.5).
func TestAccountingAcrossLadder(t *testing.T) {
	cfg := DefaultSeriesConfig()
	cfg.Budget = 2
	f, _ := NewFilter(EngineConfig{WindowNs: sec, GlobalBudget: 1 << 20, MaxSeries: 8})
	if err := f.InstallTable(TableSpec{Default: cfg}); err != nil {
		t.Fatal(err)
	}
	var out SliceSink
	const n = 500
	for i := 0; i < n; i++ {
		v := float64(i % 3)
		f.Observe(Sample{Series: 1, Seq: uint64(i + 1), EventNs: int64(i), ArrivalNs: int64(i) * 1_000_000, Value: v}, &out)
	}
	f.Flush(&out)
	var total uint64
	for _, r := range out {
		if r.Kind == KindMissing {
			continue
		}
		total += 1 + uint64(r.Verdict.Suppressed)
	}
	if total != n {
		t.Fatalf("records account for %d samples, want %d", total, n)
	}
}

// The hot path allocates nothing per sample after construction.
func TestObserveAllocatesNothing(t *testing.T) {
	e := EngineConfig{WindowNs: sec, GlobalBudget: 1 << 20, MaxSeries: 64}
	f, _ := NewFilter(e)
	out := make(SliceSink, 0, 1<<16)
	i := uint64(0)
	allocs := testing.AllocsPerRun(1000, func() {
		i++
		out = out[:0]
		f.Observe(Sample{Series: i % 16, Seq: i, EventNs: int64(i), ArrivalNs: int64(i) * 1000, Value: float64(i % 7)}, &out)
	})
	if allocs != 0 {
		t.Fatalf("%v allocations per sample", allocs)
	}
}
