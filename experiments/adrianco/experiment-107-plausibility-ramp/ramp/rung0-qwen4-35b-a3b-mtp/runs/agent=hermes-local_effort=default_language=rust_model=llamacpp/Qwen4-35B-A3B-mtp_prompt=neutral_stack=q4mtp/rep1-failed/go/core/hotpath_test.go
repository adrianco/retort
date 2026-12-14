// Unit tests for the Go hot path, mirroring the behavioural core of
// plausibility-core's test suite. The golden-corpus conformance test
// (corpus_test.go) is the byte-exact parity guarantee; these tests localise
// regressions in the individual checks and ladder rungs.

package core

import (
	"math"
	"testing"
)

func sample(id uint64, eventNs, arrivalNs int64, v float64) Sample {
	return Sample{SeriesID: id, EventTimeNs: eventNs, ArrivalTimeNs: arrivalNs, Value: v}
}

func seqSample(id uint64, eventNs, arrivalNs int64, v float64, seq uint64) Sample {
	return Sample{SeriesID: id, EventTimeNs: eventNs, ArrivalTimeNs: arrivalNs, Value: v, HasSeq: true, Seq: seq}
}

func u64p(v uint64) *uint64   { return &v }
func f64p(v float64) *float64 { return &v }
func boolp(v bool) *bool      { return &v }
func i8p(v int8) *int8        { return &v }

func testFilter(maxSeries int) (*Filter, *ThresholdTable) {
	t := NewThresholdTable(1)
	return NewFilter(t, maxSeries), t
}

// ---- verdict wire format ----

func TestVerdictWireLayout(t *testing.T) {
	v := Verdict{
		Confidence: 0xAB, Action: 0xCD, Flags: 0x1234,
		Suppressed: 0xDEADBEEF, LagMs: 0x01020304,
		FormatVersion: 1, Rung: 3, ThresholdVersion: 0x0506,
	}
	b := v.ToBytes()
	if len(b) != 16 {
		t.Fatalf("verdict must be 16 bytes, got %d", len(b))
	}
	want := [16]byte{0xAB, 0xCD, 0x34, 0x12, 0xEF, 0xBE, 0xAD, 0xDE,
		0x04, 0x03, 0x02, 0x01, 0x01, 0x03, 0x06, 0x05}
	if b != want {
		t.Fatalf("wire layout mismatch: got %x want %x", b, want)
	}
	if got := VerdictFromBytes(b); got != v {
		t.Fatalf("roundtrip mismatch: %+v vs %+v", got, v)
	}
}

func TestConfidenceSaturates(t *testing.T) {
	all := HazardBits | FlagUnchecked | FlagSummarised
	if c := Confidence(all); c != 0 {
		t.Fatalf("all flags: confidence %d, want 0", c)
	}
	if c := Confidence(0); c != 255 {
		t.Fatalf("no flags: confidence %d, want 255", c)
	}
	if c := Confidence(FlagUnchecked); c != 235 {
		t.Fatalf("unchecked: confidence %d, want 235", c)
	}
}

func TestActionRules(t *testing.T) {
	if ActionRung0(0) != ActionPass || ActionRung0(FlagUnchecked) != ActionPass {
		t.Fatal("rung-0 action: UNCHECKED alone must pass")
	}
	if ActionRung0(FlagMissing) != ActionAnnotate {
		t.Fatal("rung-0 action: hazard bits must annotate")
	}
	if ActionRung(RungDedup) != ActionDedup || ActionRung(RungSummarise) != ActionSummarise ||
		ActionRung(RungSample) != ActionSample {
		t.Fatal("non-zero rung actions wrong")
	}
}

// ---- series table ----

func TestSplitMixKnown(t *testing.T) {
	if got := SplitMix64Final(0); got != 0xE220A8397B1DCDAF {
		t.Fatalf("splitmix64_final(0) = %#x", got)
	}
}

func TestSketchBuckets(t *testing.T) {
	if _, ok := SketchBucket(math.NaN()); ok {
		t.Fatal("NaN must not map to a bucket")
	}
	// bucket = sign*32 + (magnitude bits >> 58): the top 5 bits of the
	// exponent field, so buckets group magnitudes by exponent ranges.
	for _, tc := range []struct {
		x    float64
		want int
	}{
		{0, 0},
		{math.Copysign(0, -1), 32},
		{1, 15},                            // exponent 1023 -> 1023>>6 = 15
		{2, 16},                            // exponent 1024 -> 16
		{0.5, 15},                          // exponent 1022 -> 15
		{-1, 47},                           // 32 + 15
		{math.MaxFloat64, 31},              // exponent 2046 -> 31
		{-math.MaxFloat64, 63},             // 32 + 31
		{math.SmallestNonzeroFloat64, 0},   // subnormal, exponent field 0
		{-math.SmallestNonzeroFloat64, 32}, // 32 + 0
	} {
		got, ok := SketchBucket(tc.x)
		if !ok || got != tc.want {
			t.Fatalf("SketchBucket(%v) = (%d,%v), want %d", tc.x, got, ok, tc.want)
		}
	}
	// positive magnitudes map to 0..=31, negative to 32..=63 (Rust test parity)
	for _, x := range []float64{1, 2, 1000, 1e-9, 1e9} {
		b, ok := SketchBucket(x)
		if !ok || b < 0 || b > 31 {
			t.Fatalf("positive %v -> %d out of range", x, b)
		}
	}
	for _, x := range []float64{-1, -2, -1000, -1e-9, -1e9} {
		b, ok := SketchBucket(x)
		if !ok || b < 32 || b > 63 {
			t.Fatalf("negative %v -> %d out of range", x, b)
		}
	}
}

func TestSeriesTableInsertFindReject(t *testing.T) {
	tbl := NewSeriesTable(2)
	lk := tbl.GetOrInsert(100, 1000)
	if lk.Kind != LookupInserted {
		t.Fatal("first insert must be Inserted")
	}
	if tbl.Slots[lk.Index].State.IntervalEwmaNs != 1000 {
		t.Fatal("init ewma not applied")
	}
	if idx, ok := tbl.Find(100); !ok || idx != lk.Index {
		t.Fatal("find failed")
	}
	if lk2 := tbl.GetOrInsert(100, 999); lk2.Kind != LookupFound || tbl.Slots[lk2.Index].State.IntervalEwmaNs != 1000 {
		t.Fatal("existing series must keep its ewma")
	}
	tbl.GetOrInsert(200, 0)
	if lk3 := tbl.GetOrInsert(300, 0); lk3.Kind != LookupRejected {
		t.Fatal("full table must reject")
	}
	if tbl.Len != 2 {
		t.Fatalf("len = %d, want 2", tbl.Len)
	}
}

func TestSeriesTableProbing(t *testing.T) {
	tbl := NewSeriesTable(64)
	for i := 0; i < 64; i++ {
		if lk := tbl.GetOrInsert(uint64(i)*7919, 0); lk.Kind != LookupInserted {
			t.Fatalf("insert %d failed", i)
		}
	}
	for i := 0; i < 64; i++ {
		if _, ok := tbl.Find(uint64(i) * 7919); !ok {
			t.Fatalf("missing %d", i)
		}
	}
	if tbl.GetOrInsert(999, 0).Kind != LookupRejected {
		t.Fatal("full table must reject")
	}
}

func TestSeriesTableSlotOrder(t *testing.T) {
	tbl := NewSeriesTable(16)
	seen := map[uint64]int{}
	for _, id := range []uint64{5, 9, 2, 7} {
		lk := tbl.GetOrInsert(id, 0)
		seen[id] = lk.Index
	}
	// iteration (and therefore tick/flush) is ascending slot index
	var order []uint64
	for i := range tbl.Slots {
		if tbl.Slots[i].Occupied {
			order = append(order, tbl.Slots[i].SeriesID)
		}
	}
	want := []uint64{}
	// build the expected ascending order from the recorded indices
	type pair struct {
		idx int
		id  uint64
	}
	pairs := []pair{}
	for id, idx := range seen {
		pairs = append(pairs, pair{idx, id})
	}
	for i := 0; i < len(pairs); i++ {
		for j := i + 1; j < len(pairs); j++ {
			if pairs[j].idx < pairs[i].idx {
				pairs[i], pairs[j] = pairs[j], pairs[i]
			}
		}
	}
	for _, p := range pairs {
		want = append(want, p.id)
	}
	if len(order) != len(want) {
		t.Fatalf("order len %d want %d", len(order), len(want))
	}
	for i := range order {
		if order[i] != want[i] {
			t.Fatalf("iteration order %v want %v", order, want)
		}
	}
}

// ---- config ----

func TestConfigDefaults(t *testing.T) {
	tbl := NewThresholdTable(1)
	eff := tbl.Effective(123)
	if eff.ExpectedIntervalNs != DefaultExpectedIntervalNs {
		t.Fatal("default expected interval")
	}
	if eff.Min != math.Inf(-1) || eff.Max != math.Inf(1) {
		t.Fatal("default bounds")
	}
	if eff.Monotonic || eff.Sign != 0 || eff.MaxStep != nil {
		t.Fatal("default monotonic/sign/max_step")
	}
	if eff.LagBudgetNs != DefaultExpectedIntervalNs*3 {
		t.Fatal("default lag budget = 3x expected")
	}
	if eff.HasEntry {
		t.Fatal("no entry")
	}
}

func TestConfigEntryOverrides(t *testing.T) {
	tbl := NewThresholdTable(7)
	tbl.Series[7] = SeriesEntry{
		ExpectedIntervalNs: u64p(1_000_000),
		Min:                f64p(0),
		Max:                f64p(100),
		Monotonic:          boolp(true),
		Sign:               i8p(1),
		MaxStep:            f64p(10),
		LagBudgetNs:        u64p(5_000_000),
	}
	eff := tbl.Effective(7)
	if eff.ExpectedIntervalNs != 1_000_000 || eff.Min != 0 || eff.Max != 100 ||
		!eff.Monotonic || eff.Sign != 1 || eff.MaxStep == nil || *eff.MaxStep != 10 ||
		eff.LagBudgetNs != 5_000_000 || !eff.HasEntry {
		t.Fatalf("entry overrides not applied: %+v", eff)
	}
}

// ---- hot path checks ----

func TestCleanSamplePassesUnchecked(t *testing.T) {
	f, _ := testFilter(16)
	obs := f.Observe(&Sample{SeriesID: 1, EventTimeNs: 0, ArrivalTimeNs: 0, Value: 1.5})
	if !obs.Emit {
		t.Fatal("rung 0 must emit")
	}
	if obs.Verdict.Flags != FlagUnchecked {
		t.Fatalf("flags = %d, want UNCHECKED only (cold path invalid)", obs.Verdict.Flags)
	}
	if obs.Verdict.Action != ActionPass || obs.Verdict.Rung != RungPass {
		t.Fatal("clean sample must pass at rung 0")
	}
	if obs.Verdict.Confidence != 235 {
		t.Fatalf("confidence = %d, want 235", obs.Verdict.Confidence)
	}
}

func TestCorruptedNaN(t *testing.T) {
	f, _ := testFilter(16)
	obs := f.Observe(&Sample{SeriesID: 1, EventTimeNs: 0, ArrivalTimeNs: 0, Value: math.NaN()})
	if obs.Verdict.Flags&FlagCorrupted == 0 {
		t.Fatal("NaN must be CORRUPTED")
	}
	if obs.Verdict.Action != ActionAnnotate {
		t.Fatal("hazard bits must annotate")
	}
}

func TestBoundsSignMonotonicMaxStep(t *testing.T) {
	f, tbl := testFilter(16)
	tbl.Series[1] = SeriesEntry{Min: f64p(0), Max: f64p(100), Sign: i8p(1), MaxStep: f64p(10)}
	// bounds
	obs := f.Observe(&Sample{SeriesID: 1, EventTimeNs: 0, ArrivalTimeNs: 0, Value: 150})
	if obs.Verdict.Flags&FlagOverflowed == 0 {
		t.Fatal("above max must be OVERFLOWED")
	}
	// sign
	obs = f.Observe(&Sample{SeriesID: 1, EventTimeNs: 1, ArrivalTimeNs: 1, Value: -5})
	if obs.Verdict.Flags&FlagOverflowed == 0 {
		t.Fatal("negative value on sign=+1 series must be OVERFLOWED")
	}
	// max_step (value jumped by 105 from -5... use a fresh series for a clean step test)
	f2, tbl2 := testFilter(16)
	tbl2.Series[2] = SeriesEntry{MaxStep: f64p(10)}
	f2.Observe(&Sample{SeriesID: 2, EventTimeNs: 0, ArrivalTimeNs: 0, Value: 50})
	obs = f2.Observe(&Sample{SeriesID: 2, EventTimeNs: 1, ArrivalTimeNs: 1, Value: 61})
	if obs.Verdict.Flags&FlagCorrupted == 0 {
		t.Fatal("step of 11 > max_step 10 must be CORRUPTED")
	}
	obs = f2.Observe(&Sample{SeriesID: 2, EventTimeNs: 2, ArrivalTimeNs: 2, Value: 65})
	if obs.Verdict.Flags&FlagCorrupted != 0 {
		t.Fatal("step of 4 <= max_step must not be CORRUPTED")
	}
	_ = tbl
}

func TestMonotonicReset(t *testing.T) {
	f, tbl := testFilter(16)
	tbl.Series[1] = SeriesEntry{Monotonic: boolp(true)}
	f.Observe(&Sample{SeriesID: 1, EventTimeNs: 0, ArrivalTimeNs: 0, Value: 100})
	obs := f.Observe(&Sample{SeriesID: 1, EventTimeNs: 1, ArrivalTimeNs: 1, Value: 50})
	if obs.Verdict.Flags&FlagOverflowed == 0 {
		t.Fatal("counter reset must be OVERFLOWED")
	}
}

func TestOutOfOrder(t *testing.T) {
	f, _ := testFilter(16)
	f.Observe(&Sample{SeriesID: 1, EventTimeNs: 1000, ArrivalTimeNs: 1000, Value: 1})
	obs := f.Observe(&Sample{SeriesID: 1, EventTimeNs: 900, ArrivalTimeNs: 1001, Value: 1})
	if obs.Verdict.Flags&FlagOutOfOrder == 0 {
		t.Fatal("event time going backwards must be OUT_OF_ORDER")
	}
	// seq regression
	f2, _ := testFilter(16)
	s1 := seqSample(2, 0, 0, 1, 5)
	f2.Observe(&s1)
	s2 := seqSample(2, 1, 1, 1, 5)
	obs = f2.Observe(&s2)
	if obs.Verdict.Flags&FlagOutOfOrder == 0 {
		t.Fatal("non-increasing seq must be OUT_OF_ORDER")
	}
}

func TestDelayedInclusiveBudget(t *testing.T) {
	f, tbl := testFilter(16)
	tbl.Series[1] = SeriesEntry{ExpectedIntervalNs: u64p(100_000_000)} // lag budget 300ms
	obs := f.Observe(&Sample{SeriesID: 1, EventTimeNs: 0, ArrivalTimeNs: 299_000_000, Value: 1})
	if obs.Verdict.Flags&FlagDelayed != 0 {
		t.Fatal("lag 299ms < 300ms budget must not be DELAYED")
	}
	obs = f.Observe(&Sample{SeriesID: 1, EventTimeNs: 300_000_000, ArrivalTimeNs: 600_000_000, Value: 1})
	if obs.Verdict.Flags&FlagDelayed == 0 {
		t.Fatal("lag exactly at the (inclusive) budget must be DELAYED")
	}
}

func TestTooInfrequent(t *testing.T) {
	f, _ := testFilter(16)
	// default expected interval 60s, infrequent factor 3 -> threshold 180s
	f.Observe(&Sample{SeriesID: 1, EventTimeNs: 0, ArrivalTimeNs: 0, Value: 1})
	obs := f.Observe(&Sample{SeriesID: 1, EventTimeNs: 200_000_000_000, ArrivalTimeNs: 200_000_000_000, Value: 1})
	if obs.Verdict.Flags&FlagTooInfrequent == 0 {
		t.Fatal("interval 200s > 3x60s EWMA threshold must be TOO_INFREQUENT")
	}
}

func TestEwmaUpdate(t *testing.T) {
	f, tbl := testFilter(16)
	tbl.Series[1] = SeriesEntry{ExpectedIntervalNs: u64p(100_000_000)}
	f.Observe(&Sample{SeriesID: 1, EventTimeNs: 0, ArrivalTimeNs: 0, Value: 1})
	f.Observe(&Sample{SeriesID: 1, EventTimeNs: 200_000_000, ArrivalTimeNs: 200_000_000, Value: 1})
	// ewma: init 100ms; interval 200ms; delta = (200-100)>>3 = 12 (ms-ish, in ns: 12_500_000)
	st, _ := f.Series.Find(1)
	got := f.Series.Slots[st].State.IntervalEwmaNs
	want := int64(100_000_000 + (200_000_000-100_000_000)>>3)
	if got != want {
		t.Fatalf("ewma = %d, want %d", got, want)
	}
}

func TestMissingViaTick(t *testing.T) {
	f, tbl := testFilter(16)
	tbl.Series[1] = SeriesEntry{ExpectedIntervalNs: u64p(100_000_000)} // missing period 300ms
	f.Observe(&Sample{SeriesID: 1, EventTimeNs: 0, ArrivalTimeNs: 0, Value: 1})
	recs := f.Tick(250_000_000)
	if len(recs) != 0 {
		t.Fatalf("tick before deadline fired %d records", len(recs))
	}
	recs = f.Tick(300_000_000)
	if len(recs) != 1 {
		t.Fatalf("tick at deadline fired %d records, want 1", len(recs))
	}
	r := recs[0]
	if r.Kind != RecordMissing || r.SeriesID != 1 {
		t.Fatalf("wrong missing record: %+v", r)
	}
	if r.Verdict.Flags&FlagMissing == 0 || r.Verdict.Flags&FlagUnchecked == 0 {
		t.Fatalf("missing flags = %d, want MISSING|UNCHECKED", r.Verdict.Flags)
	}
	if r.Payload.DeadlineNs != 300_000_000 {
		t.Fatalf("deadline = %d, want 300000000", r.Payload.DeadlineNs)
	}
	// re-arm: next firing at 600ms, not again at 300ms
	if recs := f.Tick(400_000_000); len(recs) != 0 {
		t.Fatal("re-armed deadline fired early")
	}
	if recs := f.Tick(600_000_000); len(recs) != 1 {
		t.Fatal("re-armed deadline did not fire")
	}
}

// ---- spike ladder ----

func TestLadderRungThresholds(t *testing.T) {
	// budget 1: c=1 pass, c=2..4 dedup, c=5..16 summarise, c>16 sample
	if rungTarget(1, 1) != RungPass || rungTarget(2, 1) != RungDedup ||
		rungTarget(4, 1) != RungDedup || rungTarget(5, 1) != RungSummarise ||
		rungTarget(16, 1) != RungSummarise || rungTarget(17, 1) != RungSample {
		t.Fatal("rung targets wrong")
	}
	// budget 100 (default): boundaries at 100/400/1600
	if rungTarget(100, 100) != RungPass || rungTarget(101, 100) != RungDedup ||
		rungTarget(400, 100) != RungDedup || rungTarget(401, 100) != RungSummarise ||
		rungTarget(1600, 100) != RungSummarise || rungTarget(1601, 100) != RungSample {
		t.Fatal("rung targets wrong (default budget)")
	}
}

func TestDedupRungRunRecord(t *testing.T) {
	f, tbl := testFilter(16)
	tbl.Budget = 1
	// sample 1: c=1 <= b -> pass rung, emits
	obs := f.Observe(&Sample{SeriesID: 1, EventTimeNs: 0, ArrivalTimeNs: 0, Value: 7})
	if !obs.Emit || obs.Verdict.Rung != RungPass {
		t.Fatal("first sample must pass")
	}
	// sample 2: c=2 > b*1... target dedup (2 <= 4) -> escalate, too rapid
	obs = f.Observe(&Sample{SeriesID: 1, EventTimeNs: 1, ArrivalTimeNs: 1, Value: 7})
	if obs.Emit || obs.Verdict.Rung != RungDedup || obs.Verdict.Flags&FlagTooRapid == 0 {
		t.Fatalf("sample 2: rung=%d emit=%v flags=%d", obs.Verdict.Rung, obs.Emit, obs.Verdict.Flags)
	}
	// sample 3: same value -> extends the run
	obs = f.Observe(&Sample{SeriesID: 1, EventTimeNs: 2, ArrivalTimeNs: 2, Value: 7})
	if obs.Emit {
		t.Fatal("dedup rung must not emit per-sample records")
	}
	// flush -> one run record covering samples 2-3
	recs := f.Flush()
	if len(recs) != 1 || recs[0].Kind != RecordRun {
		t.Fatalf("flush gave %d records, want 1 run", len(recs))
	}
	r := recs[0]
	if r.Payload.Count != 2 {
		t.Fatalf("run count = %d, want 2", r.Payload.Count)
	}
	if r.Verdict.Suppressed != 1 {
		t.Fatalf("run suppressed = %d, want 1", r.Verdict.Suppressed)
	}
	if r.Verdict.Flags&FlagSummarised == 0 || r.Verdict.Flags&FlagTooRapid == 0 {
		t.Fatalf("run flags = %d, want SUMMARISED|TOO_RAPID", r.Verdict.Flags)
	}
	if r.Verdict.Action != ActionDedup || r.Verdict.Rung != RungDedup {
		t.Fatal("run verdict action/rung wrong")
	}
	if r.Payload.Value != 7 {
		t.Fatal("run value wrong")
	}
}

func TestSummariseRungSummaryRecord(t *testing.T) {
	f, tbl := testFilter(16)
	tbl.Budget = 1
	// budget 1: c=1 pass, c=2..4 dedup, c=5..16 summarise.
	// Samples 1-3 share a value so the dedup run groups them; samples 4-5
	// (values 5, 6) land in the summary once the rung escalates at c=5.
	values := []float64{7, 7, 7, 7, 5, 6}
	for i, v := range values {
		f.Observe(&Sample{SeriesID: 1, EventTimeNs: int64(i), ArrivalTimeNs: int64(i), Value: v})
	}
	// the dedup run (samples 1-3, value 7) was flushed to pending when the
	// rung escalated to summarise at sample 4 (c=5)
	pend, ok := f.TakePending()
	if !ok || pend.Kind != RecordRun || pend.Payload.Count != 3 {
		t.Fatalf("pending = %+v (ok=%v), want run of 3", pend, ok)
	}
	if pend.Payload.Value != 7 {
		t.Fatalf("pending run value = %v, want 7", pend.Payload.Value)
	}
	if pend.Verdict.Suppressed != 2 {
		t.Fatalf("pending run suppressed = %d, want 2", pend.Verdict.Suppressed)
	}
	recs := f.Flush()
	if len(recs) != 1 || recs[0].Kind != RecordSummary {
		t.Fatalf("flush gave %d records, want 1 summary", len(recs))
	}
	r := recs[0]
	if r.Payload.Count != 2 { // samples 4 and 5 (values 5 and 6)
		t.Fatalf("summary count = %d, want 2", r.Payload.Count)
	}
	if r.Payload.Sum != 11 || r.Payload.Min != 5 || r.Payload.Max != 6 || r.Payload.Last != 6 {
		t.Fatalf("summary stats wrong: sum=%v min=%v max=%v last=%v", r.Payload.Sum, r.Payload.Min, r.Payload.Max, r.Payload.Last)
	}
	// sketch: 5.0 and 6.0 share the same exponent-range bucket
	nonzero := 0
	for _, c := range r.Payload.Sketch {
		if c > 0 {
			nonzero++
		}
	}
	if nonzero != 1 {
		t.Fatalf("sketch nonzero buckets = %d, want 1", nonzero)
	}
	if r.Payload.Sketch[16] != 2 {
		t.Fatalf("sketch[16] = %d, want 2 (5.0 and 6.0 both exponent 1023/1024 range)", r.Payload.Sketch[16])
	}
	if r.Verdict.Flags&FlagSummarised == 0 {
		t.Fatal("summary must carry SUMMARISED")
	}
	if r.Verdict.Suppressed != 1 {
		t.Fatalf("summary suppressed = %d, want 1", r.Verdict.Suppressed)
	}
}

func TestSampleRungKeepsEveryNth(t *testing.T) {
	f, tbl := testFilter(16)
	tbl.Budget = 1
	tbl.SampleKeep = 2
	// drive to the sample rung: c > 16
	emitted := 0
	for i := 0; i < 20; i++ {
		obs := f.Observe(&Sample{SeriesID: 1, EventTimeNs: int64(i), ArrivalTimeNs: int64(i), Value: 1})
		if obs.Emit {
			emitted++
		}
	}
	// samples 1..20: rung escalates pass(1) -> dedup(2-4) -> summarise(5-16) -> sample(17-20).
	// At the sample rung the counter keeps every 2nd: samples 18 and 20 (counter 18, 20 % 2 == 0).
	if emitted != 3 { // sample 1 (pass rung) + 18 + 20
		t.Fatalf("emitted = %d, want 3 (pass + 2 kept samples)", emitted)
	}
}

func TestDeescalationOneRungPerWindow(t *testing.T) {
	f, tbl := testFilter(16)
	tbl.Budget = 1
	// escalate to dedup
	f.Observe(&Sample{SeriesID: 1, EventTimeNs: 0, ArrivalTimeNs: 0, Value: 1})
	f.Observe(&Sample{SeriesID: 1, EventTimeNs: 1, ArrivalTimeNs: 1, Value: 1})
	st, _ := f.Series.Find(1)
	if f.Series.Slots[st].State.Rung != RungDedup {
		t.Fatal("expected dedup rung")
	}
	// new window (arrival >= 1s): one rung down only
	obs := f.Observe(&Sample{SeriesID: 1, EventTimeNs: 2, ArrivalTimeNs: 1_000_000_000, Value: 1})
	if f.Series.Slots[st].State.Rung != RungPass {
		t.Fatalf("rung after new window = %d, want pass (dedup-1)", f.Series.Slots[st].State.Rung)
	}
	if !obs.Emit {
		t.Fatal("pass-rung sample must emit")
	}
}

// ---- fail-open (ADR 7) ----

func TestOverCapFailOpen(t *testing.T) {
	f, _ := testFilter(2)
	f.Observe(&Sample{SeriesID: 1, EventTimeNs: 0, ArrivalTimeNs: 0, Value: 1})
	f.Observe(&Sample{SeriesID: 2, EventTimeNs: 0, ArrivalTimeNs: 0, Value: 1})
	obs := f.Observe(&Sample{SeriesID: 3, EventTimeNs: 0, ArrivalTimeNs: 0, Value: 1})
	if !obs.Emit {
		t.Fatal("over-cap samples must still emit")
	}
	if obs.Verdict.Flags != FlagUnchecked {
		t.Fatalf("over-cap flags = %d, want UNCHECKED", obs.Verdict.Flags)
	}
	if obs.Verdict.Action != ActionPass || obs.Verdict.Rung != RungPass {
		t.Fatal("over-cap verdict must pass at rung 0")
	}
	if f.Metrics.OverCapSamples != 1 {
		t.Fatalf("over_cap_samples = %d, want 1", f.Metrics.OverCapSamples)
	}
}

// ---- corpus driver ----

func TestDriverSampleFlush(t *testing.T) {
	tbl := NewThresholdTable(1)
	events := []InputEvent{
		{Kind: InputSample, Sample: Sample{SeriesID: 5, EventTimeNs: 1000, ArrivalTimeNs: 1000, Value: 1.5, HasSeq: true, Seq: 7}},
		{Kind: InputFlush, NowNs: 9000},
	}
	recs := RunDriver(tbl, events)
	if len(recs) != 1 {
		t.Fatalf("driver gave %d records, want 1", len(recs))
	}
	line := RecordToJSON(recs[0])
	want := `{"kind":"sample","series_id":"5","verdict":{"confidence":235,"action":"pass","flags":1024,"suppressed":0,"lag_ms":0,"format_version":1,"rung":0,"threshold_version":1},"value":1.5,"event_time_ns":1000,"arrival_time_ns":1000,"seq":7}`
	if line != want {
		t.Fatalf("record JSON mismatch:\n got: %s\nwant: %s", line, want)
	}
}
