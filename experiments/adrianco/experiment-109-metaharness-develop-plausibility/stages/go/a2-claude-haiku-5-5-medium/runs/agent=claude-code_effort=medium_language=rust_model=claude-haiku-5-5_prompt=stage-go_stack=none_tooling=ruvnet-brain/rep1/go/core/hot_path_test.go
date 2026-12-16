package plausibility_test

import (
	"math"
	"math/rand/v2"
	"testing"

	plausibility "plausibility/core"
)

// Behavioural tests for the Go hot path, mirroring crates/plausibility-core/tests/hot_path.rs
// case by case. Times are in nanoseconds; S is one second and MS one millisecond.

const (
	S  = int64(1_000_000_000)
	MS = int64(1_000_000)
)

func gaugeCfg() plausibility.SeriesConfig {
	return plausibility.SeriesConfig{
		Kind:               plausibility.KindGauge,
		ExpectedIntervalNs: S,
		Min:                0,
		Max:                1000,
		MaxStep:            100,
		MaxLagNs:           2 * S,
		MaxSkewNs:          S,
	}
}

func counterCfg() plausibility.SeriesConfig {
	c := gaugeCfg()
	c.Kind = plausibility.KindCounter
	c.Max = math.Inf(1)
	c.MaxStep = math.Inf(1)
	return c
}

// harness drives one series (id 1) and collects every record.
type harness struct {
	f   *plausibility.Filter
	out []plausibility.Record
}

func newHarness(cfg plausibility.SeriesConfig) *harness {
	f := plausibility.NewFilter(plausibility.DefaultTable(), 16)
	f.Register(1, cfg)
	return &harness{f: f}
}

func (h *harness) sink() plausibility.Sink {
	return func(r *plausibility.Record) { h.out = append(h.out, *r) }
}

// obs observes one sample without a sequence number and returns the OR of the flags
// of the records it emitted.
func (h *harness) obs(event, arrival int64, value float64) uint16 {
	return h.observe(event, arrival, false, 0, value)
}

func (h *harness) obsSeq(event, arrival int64, seq uint64, value float64) uint16 {
	return h.observe(event, arrival, true, seq, value)
}

func (h *harness) observe(event, arrival int64, hasSeq bool, seq uint64, value float64) uint16 {
	n := len(h.out)
	h.f.Observe(&plausibility.Sample{Series: 1, EventNs: event, ArrivalNs: arrival, HasSeq: hasSeq, Seq: seq, Value: value}, h.sink())
	var fl uint16
	for _, r := range h.out[n:] {
		fl |= r.Verdict.Flags
	}
	return fl
}

func (h *harness) tick(now int64) []plausibility.Record {
	n := len(h.out)
	h.f.Tick(now, h.sink())
	return append([]plausibility.Record(nil), h.out[n:]...)
}

func (h *harness) flush() { h.f.Flush(h.sink()) }

// clean feeds a regular clean stream of n one-second samples starting at t0.
func (h *harness) clean(t *testing.T, t0, n int64, v float64) {
	t.Helper()
	for k := int64(0); k < n; k++ {
		at := t0 + k*S
		if fl := h.obs(at, at+20*MS, v); fl != 0 {
			t.Fatalf("clean sample at %d flagged %#x", at, fl)
		}
	}
}

func TestCleanStreamPassesWithFullConfidence(t *testing.T) {
	h := newHarness(gaugeCfg())
	h.clean(t, 0, 30, 5)
	for _, r := range h.out {
		if r.Kind != plausibility.KindSample || r.Verdict.Confidence != 255 ||
			r.Verdict.Action != plausibility.ActionPass || r.Verdict.LagMs != 20 ||
			r.Verdict.Rung != plausibility.RungPass {
			t.Fatalf("unexpected clean record %+v", r)
		}
	}
}

func TestMissingFiresFromTickWithoutSample(t *testing.T) {
	h := newHarness(gaugeCfg())
	h.clean(t, 0, 5, 1)
	// last arrival 4.02 s; deadline 7.02 s
	if recs := h.tick(7 * S); len(recs) != 0 {
		t.Fatalf("missing fired early: %+v", recs)
	}
	recs := h.tick(7*S + 100*MS)
	if len(recs) != 1 {
		t.Fatalf("want one missing record, got %d", len(recs))
	}
	m := recs[0]
	if m.Kind != plausibility.KindMissing || m.TFirstNs != 4*S+20*MS+3*S ||
		m.Verdict.Flags != plausibility.FlagMissing || m.Verdict.Confidence != 0 {
		t.Fatalf("bad missing record %+v", m)
	}
	if got := h.tick(20 * S); len(got) != 0 {
		t.Fatal("missing fired twice for one gap")
	}
	if fl := h.obs(21*S, 21*S, 1); fl&plausibility.FlagInfrequent == 0 {
		t.Fatalf("sample after a long gap not INFREQUENT: %#x", fl)
	}
}

func TestMissingFarFutureOrderedByDeadlineThenSeries(t *testing.T) {
	f := plausibility.NewFilter(plausibility.DefaultTable(), 8)
	for _, id := range []uint64{9, 3, 5} {
		f.Register(id, gaugeCfg())
		f.Observe(&plausibility.Sample{Series: id, EventNs: 0, ArrivalNs: 0, Value: 1}, func(*plausibility.Record) {})
	}
	var ids []uint64
	f.Tick(500*S, func(r *plausibility.Record) { ids = append(ids, r.Series) })
	want := []uint64{3, 5, 9}
	if len(ids) != len(want) {
		t.Fatalf("fired %v, want %v", ids, want)
	}
	for i := range want {
		if ids[i] != want[i] {
			t.Fatalf("fired %v, want %v", ids, want)
		}
	}
}

func TestTickEarlierThanPreviousIsIgnored(t *testing.T) {
	h := newHarness(gaugeCfg())
	h.obs(0, 0, 1)
	if recs := h.tick(10 * S); len(recs) != 1 {
		t.Fatalf("first missing did not fire, got %d records", len(recs))
	}
	// A late-arriving sample whose deadline (2 s + 3 s = 5 s) is already past.
	h.obs(2*S, 2*S, 1)
	if recs := h.tick(5 * S); len(recs) != 0 {
		t.Fatalf("tick earlier than the previous tick fired records: %+v", recs)
	}
	if recs := h.tick(10 * S); len(recs) != 1 {
		t.Fatalf("deadline not fired by the next tick, got %d records", len(recs))
	}
}

func TestCounterDecreaseNegativeAndInfIsOverflow(t *testing.T) {
	h := newHarness(counterCfg())
	h.clean(t, 0, 3, 100)
	if fl := h.obs(3*S, 3*S, 150); fl != 0 {
		t.Fatalf("increase flagged %#x", fl)
	}
	if fl := h.obs(4*S, 4*S, 3); fl&plausibility.FlagOverflow == 0 {
		t.Fatal("decrease not OVERFLOW")
	}
	if fl := h.obs(5*S, 5*S, 4); fl != 0 {
		t.Fatalf("after a wrap the counter should resume, got %#x", fl)
	}
	if fl := h.obs(6*S, 6*S, math.Inf(1)); fl&plausibility.FlagOverflow == 0 {
		t.Fatal("+Inf not OVERFLOW")
	}
	if fl := h.obs(7*S, 7*S, -1); fl&plausibility.FlagOverflow == 0 {
		t.Fatal("negative counter not OVERFLOW")
	}
}

func TestBoundsNaNStepAndSkewAreCorrupted(t *testing.T) {
	h := newHarness(gaugeCfg())
	h.clean(t, 0, 3, 50)
	checks := []struct {
		name string
		fl   uint16
	}{
		{"NaN", h.obs(3*S, 3*S, math.NaN())},
		{"above max", h.obs(4*S, 4*S, 5000)},
		{"below min", h.obs(5*S, 5*S, -1)},
	}
	for _, c := range checks {
		if c.fl&plausibility.FlagCorrupted == 0 {
			t.Errorf("%s not CORRUPTED", c.name)
		}
	}
	if fl := h.obs(6*S, 6*S, 60); fl != 0 {
		t.Fatalf("value compared against last good value flagged %#x", fl)
	}
	if fl := h.obs(7*S, 7*S, 500); fl&plausibility.FlagCorrupted == 0 {
		t.Fatal("step above max_step not CORRUPTED")
	}
	if fl := h.obs(10*S, 8*S, 500); fl&plausibility.FlagCorrupted == 0 {
		t.Fatal("event time ahead of arrival beyond skew not CORRUPTED")
	}
}

func TestOutOfOrderBySeqAndEventTime(t *testing.T) {
	h := newHarness(gaugeCfg())
	if fl := h.obsSeq(0, 0, 1, 1); fl != 0 {
		t.Fatal("first sample flagged")
	}
	if fl := h.obsSeq(S, S, 2, 1); fl != 0 {
		t.Fatal("second sample flagged")
	}
	if fl := h.obsSeq(2*S, 2*S, 2, 1); fl&plausibility.FlagOutOfOrder == 0 {
		t.Fatal("duplicate seq not OUT_OF_ORDER")
	}
	if fl := h.obsSeq(S/2, 2*S, 9, 1); fl&plausibility.FlagOutOfOrder == 0 {
		t.Fatal("event time behind last event not OUT_OF_ORDER")
	}
	if fl := h.obsSeq(3*S, 3*S, 10, 1); fl != 0 {
		t.Fatalf("in-order sample after out-of-order flagged %#x", fl)
	}
}

func TestBurstClimbsEveryRungAndCountsSurvive(t *testing.T) {
	h := newHarness(gaugeCfg())
	h.clean(t, 0, 3, 5)
	// budget = max(4, 2*1s/1s) = 4; 200 samples in one window reach every rung
	t0 := 10 * S
	var flagged uint16
	for k := int64(0); k < 200; k++ {
		at := t0 + k*4*MS
		v := 5 + float64(k%7)
		if k%3 == 0 {
			v = 7
		}
		flagged |= h.obs(at, at, v)
	}
	if flagged&plausibility.FlagTooRapid == 0 {
		t.Fatal("burst not TOO_RAPID")
	}
	if r, _ := h.f.RungOf(1); r != plausibility.RungSample {
		t.Fatalf("rung %v, want sample", r)
	}
	h.flush()
	rungs := map[plausibility.Rung]bool{}
	var total uint64
	for _, r := range h.out {
		rungs[r.Verdict.Rung] = true
		total += 1 + uint64(r.Verdict.Suppressed)
		if (r.Verdict.Suppressed > 0) != (r.Verdict.Flags&plausibility.FlagSummarised != 0) {
			t.Fatalf("SUMMARISED inconsistent with suppressed: %+v", r.Verdict)
		}
	}
	if len(rungs) != 4 {
		t.Fatalf("not every rung used: %v", rungs)
	}
	// 3 clean samples + 200 burst samples; every sample represented exactly once
	if total != 203 {
		t.Fatalf("accounted %d samples, want 203", total)
	}
	// de-escalation is at most one rung per elapsed window
	last := plausibility.RungSample
	for k := int64(0); k < 4; k++ {
		at := t0 + (k+1)*S
		h.obs(at, at, 5)
		r, _ := h.f.RungOf(1)
		if r+1 < last || r > last {
			t.Fatalf("rung went %v -> %v in one window", last, r)
		}
		last = r
	}
	if last != plausibility.RungPass {
		t.Fatalf("did not return to pass, at %v", last)
	}
}

func TestDedupCollapsesIdenticalValues(t *testing.T) {
	cfg := gaugeCfg()
	cfg.Budget = 2
	h := newHarness(cfg)
	for k := int64(0); k < 8; k++ {
		h.obs(k*100*MS, k*100*MS, 3)
	}
	h.flush()
	var runs []plausibility.Record
	for _, r := range h.out {
		if r.Kind == plausibility.KindRun {
			runs = append(runs, r)
		}
	}
	if len(runs) != 1 {
		t.Fatalf("want one run, got %d", len(runs))
	}
	run := runs[0]
	if run.Count != 6 || run.Verdict.Suppressed != 5 || run.Sum != 18 {
		t.Fatalf("bad run %+v", run)
	}
	if run.Verdict.Flags&plausibility.FlagTooRapid == 0 {
		t.Fatal("run not TOO_RAPID")
	}
}

func TestGlobalBudgetSetsTooRapid(t *testing.T) {
	tbl := plausibility.DefaultTable()
	tbl.GlobalBudget = 3
	f := plausibility.NewFilter(tbl, 16)
	tooRapid := 0
	for id := uint64(0); id < 5; id++ {
		f.Observe(&plausibility.Sample{Series: id, EventNs: 0, ArrivalNs: 0, Value: 1}, func(r *plausibility.Record) {
			if r.Verdict.Flags&plausibility.FlagTooRapid != 0 {
				tooRapid++
			}
		})
	}
	if tooRapid != 2 {
		t.Fatalf("%d records TOO_RAPID, want 2", tooRapid)
	}
}

func TestInfrequentAndDelayed(t *testing.T) {
	h := newHarness(gaugeCfg())
	h.clean(t, 0, 3, 5)
	if fl := h.obs(5*S, 5*S, 5); fl&plausibility.FlagInfrequent == 0 {
		t.Fatal("gap of 2 intervals after 2 s not INFREQUENT")
	}
	if fl := h.obs(6*S, 9*S, 5); fl&plausibility.FlagDelayed == 0 {
		t.Fatal("lag of 3 s above 2 s not DELAYED")
	}
	last := h.out[len(h.out)-1]
	if last.Verdict.LagMs != 3000 || last.Verdict.Confidence != 255-64 {
		t.Fatalf("bad delayed verdict %+v", last.Verdict)
	}
}

func TestCapFailsOpenWithUnchecked(t *testing.T) {
	f := plausibility.NewFilter(plausibility.DefaultTable(), 2)
	var out []plausibility.Record
	for id := uint64(0); id < 4; id++ {
		f.Observe(&plausibility.Sample{Series: id, EventNs: 0, ArrivalNs: 0, Value: 1}, func(r *plausibility.Record) {
			out = append(out, *r)
		})
	}
	if len(out) != 4 {
		t.Fatalf("%d records, want 4 (cap must not drop samples)", len(out))
	}
	for _, r := range out[2:] {
		if r.Verdict.Flags != plausibility.FlagUnchecked || r.Verdict.Action != plausibility.ActionAnnotate {
			t.Fatalf("over-cap record %+v", r.Verdict)
		}
	}
	if st := f.Stats(); st.OverCapSamples != 2 || st.Series != 2 {
		t.Fatalf("stats %+v", st)
	}
}

func TestColdRequiredAndExpiredSetsUnchecked(t *testing.T) {
	tbl := plausibility.DefaultTable()
	tbl.ColdMode = plausibility.ColdRequired
	tbl.ColdValidUntilNs = 5 * S
	f := plausibility.NewFilter(tbl, 4)
	var flags []uint16
	for k := int64(0); k < 10; k++ {
		f.Observe(&plausibility.Sample{Series: 1, EventNs: k * S, ArrivalNs: k * S, Value: 1}, func(r *plausibility.Record) {
			flags = append(flags, r.Verdict.Flags)
		})
	}
	for i, fl := range flags {
		want := uint16(0)
		if i >= 6 {
			want = plausibility.FlagUnchecked
		}
		if fl != want {
			t.Fatalf("record %d flags %#x, want %#x", i, fl, want)
		}
	}
}

func TestVerdictBytesFromRecordsDecode(t *testing.T) {
	h := newHarness(gaugeCfg())
	h.clean(t, 0, 3, 1)
	h.obs(3*S, 3*S, math.NaN())
	for _, r := range h.out {
		b := r.Verdict.Encode()
		got, err := plausibility.DecodeVerdict(b)
		if err != nil || got != r.Verdict {
			t.Fatalf("round trip failed: %v %+v vs %+v", err, got, r.Verdict)
		}
	}
}

// TestPropertyAccountingOnRandomStreams checks the invariants that hold for every input
// (the Rust property test, ported): every sample is represented exactly once, SUMMARISED
// iff suppressed > 0, confidence is the penalty sum, and the hot path never sets a
// cold-path flag.
func TestPropertyAccountingOnRandomStreams(t *testing.T) {
	const cold = plausibility.FlagZeroed | plausibility.FlagCoordination | plausibility.FlagDegradation
	for seed := uint64(1); seed <= 200; seed++ {
		rng := rand.New(rand.NewPCG(seed, 7))
		f := plausibility.NewFilter(plausibility.DefaultTable(), 3)
		var samples uint64
		var accounted uint64
		var checkErr string
		sink := func(r *plausibility.Record) {
			if r.Kind != plausibility.KindMissing {
				accounted += 1 + uint64(r.Verdict.Suppressed)
			}
			if (r.Verdict.Suppressed > 0) != (r.Verdict.Flags&plausibility.FlagSummarised != 0) {
				checkErr = "SUMMARISED inconsistent"
			}
			if r.Verdict.Flags&cold != 0 {
				checkErr = "cold flag set by hot path"
			}
			if r.Verdict.Confidence != plausibility.Confidence(r.Verdict.Flags, &plausibility.DefaultPenalties) {
				checkErr = "confidence is not the penalty sum"
			}
		}
		now := int64(0)
		for k := 0; k < 2000; k++ {
			switch rng.IntN(20) {
			case 0:
				f.Tick(now+rng.Int64N(3*S), sink)
			default:
				now += rng.Int64N(50 * MS)
				v := float64(rng.IntN(100))
				switch rng.IntN(12) {
				case 0:
					v = math.NaN()
				case 1:
					v = math.Inf(1)
				case 2:
					v = -v
				}
				id := uint64(rng.IntN(4)) // one more series than the cap: exercises fail-open
				f.Observe(&plausibility.Sample{Series: id, EventNs: now - rng.Int64N(S), ArrivalNs: now, HasSeq: rng.IntN(2) == 0, Seq: uint64(rng.IntN(50)), Value: v}, sink)
				samples++
			}
		}
		f.Flush(sink)
		if checkErr != "" {
			t.Fatalf("seed %d: %s", seed, checkErr)
		}
		if accounted != samples {
			t.Fatalf("seed %d: accounted %d of %d samples", seed, accounted, samples)
		}
	}
}

// TestHotPathDoesNotAllocatePerSample checks the no-allocation rule (ADR 7, SPEC 4.3):
// observing, ticking and flushing known series allocates nothing.
func TestHotPathDoesNotAllocatePerSample(t *testing.T) {
	f := plausibility.NewFilter(plausibility.DefaultTable(), 64)
	for id := uint64(1); id <= 32; id++ {
		f.Register(id, gaugeCfg())
	}
	emit := func(r *plausibility.Record) {}
	k := int64(0)
	allocs := testing.AllocsPerRun(200, func() {
		for i := 0; i < 50; i++ {
			k++
			at := k * MS
			f.Observe(&plausibility.Sample{Series: uint64(1 + k%32), EventNs: at, ArrivalNs: at, Value: float64(k % 500)}, emit)
		}
		f.Tick(k*MS, emit)
		f.Flush(emit)
	})
	if allocs != 0 {
		t.Fatalf("hot path allocated %.1f times per run", allocs)
	}
}
