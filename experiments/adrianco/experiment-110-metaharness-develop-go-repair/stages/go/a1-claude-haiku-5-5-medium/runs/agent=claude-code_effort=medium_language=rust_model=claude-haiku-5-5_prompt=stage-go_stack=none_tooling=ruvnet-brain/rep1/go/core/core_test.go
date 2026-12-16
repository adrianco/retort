package core

import (
	"bytes"
	"math"
	"math/rand"
	"testing"
)

// ---- helpers ----------------------------------------------------------------------

func testTable() ThresholdTable {
	t := DefaultTable()
	t.WindowNs = 1_000_000_000
	return t
}

// collect returns an Emit that appends a copy of every record.
func collect(out *[]Record) Emit {
	return func(r *Record) { *out = append(*out, *r) }
}

const sec = int64(1_000_000_000)

func gaugeSample(series uint64, event, arrival int64, v float64) Sample {
	return Sample{Series: series, EventNs: event, ArrivalNs: arrival, Value: v}
}

// ---- verdict format (ADR 2, SPEC.md 2) --------------------------------------------

func TestVerdictLayout(t *testing.T) {
	v := Verdict{
		Confidence:       200,
		Action:           ActionSummarise,
		Flags:            FlagTooRapid | FlagSummarised,
		Suppressed:       0x01020304,
		LagMs:            0xA0B0C0D0,
		FormatVersion:    1,
		Rung:             RungSummarise,
		ThresholdVersion: 0x1234,
	}
	want := [VerdictSize]byte{200, 3, 0x20, 0x08, 4, 3, 2, 1, 0xD0, 0xC0, 0xB0, 0xA0, 1, 2, 0x34, 0x12}
	if got := v.Bytes(); got != want {
		t.Fatalf("layout\n got %v\nwant %v", got, want)
	}
	back, err := DecodeVerdict(want)
	if err != nil || back != v {
		t.Fatalf("round trip: %v %+v", err, back)
	}
}

func TestDecodeRejects(t *testing.T) {
	base := Verdict{Confidence: 1, FormatVersion: 1}.Bytes()
	cases := map[string]func(b *[VerdictSize]byte){
		"reserved flag bit": func(b *[VerdictSize]byte) { b[3] = 0x10 },
		"format version 2":  func(b *[VerdictSize]byte) { b[12] = 2 },
		"action 5":          func(b *[VerdictSize]byte) { b[1] = 5 },
		"rung 4":            func(b *[VerdictSize]byte) { b[13] = 4 },
	}
	for name, mut := range cases {
		b := base
		mut(&b)
		if _, err := DecodeVerdict(b); err == nil {
			t.Errorf("%s: accepted", name)
		}
	}
}

func TestConfidence(t *testing.T) {
	p := DefaultPenalties
	cases := []struct {
		f    uint16
		want uint8
	}{
		{0, 255},
		{FlagSummarised, 255},
		{FlagDelayed, 191},
		{FlagMissing, 0},
		{FlagOverflow | FlagCorrupted, 0},
		{FlagTooRapid | FlagUnchecked, 191},
	}
	for _, c := range cases {
		if got := Confidence(c.f, &p); got != c.want {
			t.Errorf("flags %#x: got %d want %d", c.f, got, c.want)
		}
	}
}

// ---- sketch (ADR 5, SPEC.md 5.4) ----------------------------------------------------

func TestSketchKeys(t *testing.T) {
	prev, _ := SketchKey(0.001)
	for x := 0.001; x < 1e6; x *= 1.01 {
		k, ok := SketchKey(x)
		if !ok || k < prev {
			t.Fatalf("key(%g)=%d not monotone (prev %d)", x, k, prev)
		}
		prev = k
	}
	if k, _ := SketchKey(math.Copysign(0, -1)); k != 0 {
		t.Errorf("-0 key %d", k)
	}
	k2, _ := SketchKey(2)
	km2, _ := SketchKey(-2)
	if km2 != -k2 {
		t.Errorf("negative key not negated")
	}
	if _, ok := SketchKey(math.NaN()); ok {
		t.Error("NaN has a key")
	}
	if _, ok := SketchKey(math.Inf(1)); ok {
		t.Error("+Inf has a key")
	}
}

func TestSketchFullMergesIntoNearest(t *testing.T) {
	var s Sketch
	for i := 0; i < 100; i++ {
		s.Add(math.Pow(2, float64(i-50)))
	}
	s.Add(math.NaN())
	if int(s.Len) != SketchSlots || s.Total() != 100 {
		t.Fatalf("len %d total %d", s.Len, s.Total())
	}
}

// ---- arithmetic -------------------------------------------------------------------

func TestSaturatingArithmetic(t *testing.T) {
	if satAdd(math.MaxInt64, 1) != math.MaxInt64 || satAdd(math.MinInt64, -1) != math.MinInt64 {
		t.Error("satAdd")
	}
	if satSub(math.MinInt64, 1) != math.MinInt64 || satSub(math.MaxInt64, -1) != math.MaxInt64 {
		t.Error("satSub")
	}
	if satMul(math.MaxInt64, 2) != math.MaxInt64 || satMul(math.MaxInt64, -2) != math.MinInt64 {
		t.Error("satMul")
	}
	if satMul(-1, math.MinInt64) != math.MaxInt64 {
		t.Error("satMul -1*min")
	}
	if satNeg(math.MinInt64) != math.MaxInt64 {
		t.Error("satNeg")
	}
	if floorDiv(-1, 1_000) != -1 || floorDiv(-1000, 1000) != -1 || floorDiv(999, 1000) != 0 {
		t.Error("floorDiv")
	}
	if lagMsOf(-5) != 0 || lagMsOf(3_000_000) != 3 || lagMsOf(math.MaxInt64) != math.MaxUint32 {
		t.Error("lagMsOf")
	}
}

// ---- budgets (SPEC.md 4.2) ----------------------------------------------------------

func TestBudget(t *testing.T) {
	tab := DefaultTable()
	if b := tab.Budget(SeriesConfig{ExpectedIntervalNs: sec}); b != 4 {
		t.Errorf("1 s interval: budget %d want 4 (2*1s/1s=2 clamped up)", b)
	}
	if b := tab.Budget(SeriesConfig{ExpectedIntervalNs: sec / 10}); b != 20 {
		t.Errorf("100 ms interval: budget %d want 20", b)
	}
	if b := tab.Budget(SeriesConfig{ExpectedIntervalNs: sec, Budget: 7}); b != 7 {
		t.Errorf("configured budget %d", b)
	}
}

// ---- hazards (SPEC.md 5) ------------------------------------------------------------

func TestPassThroughIsClean(t *testing.T) {
	f := NewFilter(testTable(), 16)
	var out []Record
	f.Register(1, DefaultSeriesConfig())
	f.Observe(gaugeSample(1, 0, 10_000_000, 5), collect(&out))
	if len(out) != 1 {
		t.Fatalf("records %d", len(out))
	}
	v := out[0].Verdict
	if v.Flags != 0 || v.Action != ActionPass || v.Confidence != 255 || v.Rung != RungPass {
		t.Fatalf("clean sample verdict %+v", v)
	}
}

func TestValueHazards(t *testing.T) {
	cases := []struct {
		name   string
		kind   Kind
		v      float64
		prev   float64
		hazard uint16
	}{
		{"nan", KindGauge, math.NaN(), 0, FlagCorrupted},
		{"+inf", KindGauge, math.Inf(1), 0, FlagOverflow},
		{"counter negative", KindCounter, -1, 0, FlagOverflow},
		{"counter reset", KindCounter, 3, 100, FlagOverflow},
		{"gauge step", KindGauge, 1e12, 5, FlagCorrupted},
	}
	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) {
			f := NewFilter(testTable(), 4)
			cfg := DefaultSeriesConfig()
			cfg.Kind = c.kind
			cfg.MaxStep = 1000
			f.Register(7, cfg)
			var out []Record
			if c.prev != 0 {
				f.Observe(gaugeSample(7, 1*sec, 1*sec+1, c.prev), collect(&out))
			}
			out = out[:0]
			f.Observe(gaugeSample(7, 2*sec, 2*sec+1, c.v), collect(&out))
			if len(out) != 1 || out[0].Verdict.Flags&c.hazard == 0 {
				t.Fatalf("want hazard %#x, got %+v", c.hazard, out)
			}
		})
	}
}

func TestOutOfOrderAndDelayedAndSkew(t *testing.T) {
	f := NewFilter(testTable(), 4)
	f.Register(1, DefaultSeriesConfig())
	var out []Record
	f.Observe(gaugeSample(1, 5*sec, 5*sec, 1), collect(&out))
	f.Observe(gaugeSample(1, 4*sec, 5*sec+1, 1), collect(&out)) // event goes backwards
	if out[1].Verdict.Flags&FlagOutOfOrder == 0 {
		t.Error("out-of-order not flagged")
	}
	out = out[:0]
	f.Observe(gaugeSample(1, 6*sec, 9*sec, 1), collect(&out)) // lag 3 s > 2 s
	if out[0].Verdict.Flags&FlagDelayed == 0 {
		t.Error("delayed not flagged")
	}
	out = out[:0]
	f.Observe(gaugeSample(1, 20*sec, 10*sec, 1), collect(&out)) // arrival 10 s before event 20 s: skew > 1 s
	if out[0].Verdict.Flags&FlagCorrupted == 0 {
		t.Error("clock skew not flagged")
	}
}

func TestInfrequent(t *testing.T) {
	f := NewFilter(testTable(), 4)
	f.Register(1, DefaultSeriesConfig()) // expected 10 s, factor 2 -> gap > 20 s
	var out []Record
	f.Observe(gaugeSample(1, 0, 0, 1), collect(&out))
	f.Observe(gaugeSample(1, 25*sec, 25*sec, 1), collect(&out))
	if out[1].Verdict.Flags&FlagInfrequent == 0 {
		t.Error("gap 25 s not flagged infrequent")
	}
}

func TestMissingFiresOnceInDeadlineOrder(t *testing.T) {
	f := NewFilter(testTable(), 8)
	var out []Record
	// Both deadlines are arrival + 3 x 10 s = 30 s; ids decide the order.
	f.Observe(gaugeSample(9, 0, 0, 1), collect(&out))
	f.Observe(gaugeSample(3, 0, 0, 1), collect(&out))
	f.Observe(gaugeSample(5, 0, 0, 1), collect(&out))
	out = out[:0]
	f.Tick(29*sec, collect(&out))
	if len(out) != 0 {
		t.Fatalf("fired early: %d records", len(out))
	}
	f.Tick(31*sec, collect(&out))
	if len(out) != 3 {
		t.Fatalf("records %d, want 3 missing", len(out))
	}
	for i, want := range []uint64{3, 5, 9} {
		r := out[i]
		if r.Kind != RecordMissing || r.Series != want || r.Verdict.Flags != FlagMissing || r.Verdict.Confidence != 0 {
			t.Errorf("missing record %d: %+v", i, r)
		}
		if r.TFirstNs != 30*sec {
			t.Errorf("deadline %d", r.TFirstNs)
		}
	}
	out = out[:0]
	f.Tick(100*sec, collect(&out))
	if len(out) != 0 {
		t.Fatalf("missing fired twice: %d", len(out))
	}
}

func TestTooRapidAndLadder(t *testing.T) {
	f := NewFilter(testTable(), 4)
	f.Register(1, DefaultSeriesConfig()) // budget 4 per second
	var out []Record
	for i := 0; i < 70; i++ {
		ts := int64(i) * 10_000_000 // 100 per second, all inside window 0
		f.Observe(gaugeSample(1, ts, ts, float64(i%3)), collect(&out))
	}
	f.Flush(collect(&out))
	rungs := map[Rung]bool{}
	for _, r := range out {
		rungs[r.Verdict.Rung] = true
	}
	for _, want := range []Rung{RungPass, RungDedup, RungSummarise, RungSample} {
		if !rungs[want] {
			t.Errorf("rung %v never reached", want)
		}
	}
	if r, _ := f.RungOf(1); r != RungSample {
		t.Errorf("final rung %v", r)
	}
}

func TestDedupRunIsOneRecord(t *testing.T) {
	f := NewFilter(testTable(), 4)
	f.Register(1, DefaultSeriesConfig())
	var out []Record
	for i := 0; i < 10; i++ {
		ts := int64(i) * 10_000_000
		f.Observe(gaugeSample(1, ts, ts, 42), collect(&out))
	}
	// 10 samples, budget 4: window reaches dedup only after 5 samples (count > 4).
	// The run is closed by a value change or the flush.
	f.Observe(gaugeSample(1, 200_000_000, 200_000_000, 43), collect(&out))
	f.Flush(collect(&out))
	var runs []Record
	for _, r := range out {
		if r.Kind == RecordRun {
			runs = append(runs, r)
		}
	}
	if len(runs) == 0 || runs[0].Verdict.Action != ActionDedup {
		t.Fatalf("no dedup run: %+v", out)
	}
	if runs[0].Value != 42 || runs[0].Verdict.Suppressed != runs[0].Count-1 {
		t.Errorf("run %+v", runs[0])
	}
}

func TestOverCapFailsOpen(t *testing.T) {
	f := NewFilter(testTable(), 2)
	var out []Record
	f.Observe(gaugeSample(1, 0, 0, 1), collect(&out))
	f.Observe(gaugeSample(2, 0, 0, 1), collect(&out))
	f.Observe(gaugeSample(3, 0, 0, 7), collect(&out)) // table full
	last := out[len(out)-1]
	if last.Verdict.Flags != FlagUnchecked || last.Verdict.Action != ActionAnnotate || last.Verdict.Rung != RungPass {
		t.Fatalf("over-cap verdict %+v", last.Verdict)
	}
	if f.Contains(3) {
		t.Error("over-cap series was stored")
	}
	if f.Stats().OverCapSamples != 1 {
		t.Errorf("over-cap counter %d", f.Stats().OverCapSamples)
	}
}

func TestColdRequiredMarksUnchecked(t *testing.T) {
	tab := testTable()
	tab.ColdMode = ColdRequired
	tab.ColdValidUntilNs = 5 * sec
	f := NewFilter(tab, 4)
	f.Register(1, DefaultSeriesConfig())
	var out []Record
	f.Observe(gaugeSample(1, 1*sec, 1*sec, 1), collect(&out))
	f.Observe(gaugeSample(1, 6*sec, 6*sec, 1), collect(&out))
	if out[0].Verdict.Flags != 0 || out[1].Verdict.Flags&FlagUnchecked == 0 {
		t.Fatalf("cold validity: %+v %+v", out[0].Verdict, out[1].Verdict)
	}
}

func TestHotPathNeverSetsColdHazards(t *testing.T) {
	f := NewFilter(testTable(), 4)
	f.Register(1, DefaultSeriesConfig())
	var out []Record
	f.Observe(gaugeSample(1, 0, 0, 1), collect(&out))
	for _, r := range out {
		if r.Verdict.Flags&(FlagZeroed|FlagCoordination|FlagDegradation) != 0 {
			t.Error("cold hazard set by hot path")
		}
	}
}

// ---- property test: accounting and flag soundness (ADR 4 layer 3) -------------------

func TestAccountingProperty(t *testing.T) {
	rng := rand.New(rand.NewSource(1))
	for trial := 0; trial < 200; trial++ {
		tab := testTable()
		tab.SampleKeep = uint32(1 + rng.Intn(5))
		f := NewFilter(tab, 3)
		for s := 0; s < 4; s++ {
			cfg := DefaultSeriesConfig()
			if s%2 == 0 {
				cfg.Kind = KindCounter
			}
			f.Register(uint64(s+1), cfg)
		}
		var out []Record
		var n uint64
		arrival := int64(0)
		for i := 0; i < 2000; i++ {
			arrival += int64(rng.Intn(40_000_000))
			smp := Sample{
				Series:    uint64(1 + rng.Intn(5)), // 5 series, cap 3: includes over-cap
				EventNs:   arrival - int64(rng.Intn(3_000_000_000)),
				ArrivalNs: arrival,
				Value:     float64(rng.Intn(4)),
			}
			if rng.Intn(20) == 0 {
				smp.Value = math.NaN()
			}
			if rng.Intn(3) == 0 {
				smp.HasSeq, smp.Seq = true, uint64(i)
			}
			n++
			f.Observe(smp, collect(&out))
			if rng.Intn(50) == 0 {
				f.Tick(arrival, collect(&out))
			}
		}
		f.Flush(collect(&out))

		var weight uint64
		for i := range out {
			r := &out[i]
			if r.Kind != RecordMissing {
				weight += 1 + uint64(r.Verdict.Suppressed)
			}
			summarised := r.Verdict.Flags&FlagSummarised != 0
			if summarised != (r.Verdict.Suppressed > 0) {
				t.Fatalf("trial %d: SUMMARISED iff suppressed>0 violated: %+v", trial, r)
			}
			if r.Verdict.Flags&^HazardMask&^(FlagUnchecked|FlagSummarised) != 0 {
				t.Fatalf("trial %d: reserved bits set", trial)
			}
			if _, err := DecodeVerdict(r.Verdict.Bytes()); err != nil {
				t.Fatalf("trial %d: verdict does not round-trip", trial)
			}
		}
		if weight != n {
			t.Fatalf("trial %d: accounted %d samples, fed %d", trial, weight, n)
		}
	}
}

// ---- stream round trip and CLI-facing behaviour ---------------------------------------

func TestRecordJSONRoundTrip(t *testing.T) {
	r := Record{
		Kind: RecordSummary, Series: 1 << 60, TFirstNs: -3, TLastNs: 4, EventNs: 5,
		Value: math.NaN(), Count: 3, Sum: 1e-7, Min: math.Inf(-1), Max: 2.5,
		Verdict: Verdict{Confidence: 1, Action: ActionSummarise, Flags: FlagSummarised, Suppressed: 2, LagMs: 9, FormatVersion: 1, Rung: RungSummarise, ThresholdVersion: 3},
	}
	r.Sketch.Add(1.5)
	r.Sketch.Add(-0.25)
	line := RecordJSON(&r)
	back, err := ParseRecord([]byte(line))
	if err != nil {
		t.Fatal(err)
	}
	if d := RecordDiff(&r, &back); d != "" {
		t.Fatalf("differs in %s: %s", d, line)
	}
}

func TestStreamReplayAndSeqFields(t *testing.T) {
	in := []byte(`{"type":"table","version":1,"window_ns":1000000000,"global_budget":100000,"sample_keep":10,"missing_factor":3,"infrequent_factor":2,"cold_mode":"disabled","cold_valid_until_ns":-9223372036854775808,"penalties":[255,128,192,192,96,32,64,64,64,64,32,0],"max_series":4}
{"type":"series","series":"18446744073709551615","name":"x","kind":"counter","expected_interval_ns":1000000000,"min":0.0,"max":"+Inf","max_step":"+Inf","max_lag_ns":2000000000,"max_skew_ns":1000000000,"budget":0}
{"type":"sample","series":"18446744073709551615","event_ns":0,"arrival_ns":0,"seq":"17","value":41.2}
{"type":"sample","series":"18446744073709551615","event_ns":1000000000,"arrival_ns":1000000000,"seq":null,"value":"NaN"}
{"type":"tick","now_ns":5000000000}
{"type":"flush"}
`)
	lines, err := ParseInput(bytes.NewReader(in))
	if err != nil {
		t.Fatal(err)
	}
	var out []Record
	if err := Replay(lines, collect(&out)); err != nil {
		t.Fatal(err)
	}
	if len(out) != 3 {
		t.Fatalf("records %d", len(out))
	}
	if out[0].Series != math.MaxUint64 || out[0].Value != 41.2 || out[1].Verdict.Flags&FlagCorrupted == 0 {
		t.Fatalf("unexpected %+v", out)
	}
	if out[2].Kind != RecordMissing {
		t.Fatalf("expected missing at tick, got %v", out[2].Kind)
	}
}

func TestDecodeRecordRejectsBadLine(t *testing.T) {
	if _, err := ParseInputLine([]byte(`{"type":"bogus"}`)); err == nil {
		t.Error("unknown type accepted")
	}
	if _, err := ParseInputLine([]byte(`{"type":"tick"}`)); err == nil {
		t.Error("tick without now_ns accepted")
	}
}
