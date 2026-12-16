package core

import (
	"math"
	"testing"
)

const (
	S  = int64(1_000_000_000)
	MS = int64(1_000_000)
)

func gauge() SeriesConfig {
	return SeriesConfig{Kind: KindGauge, ExpectedIntervalNs: S, Min: 0, Max: 1000, MaxStep: 100, MaxLagNs: 2 * S, MaxSkewNs: S}
}

func counter() SeriesConfig {
	c := gauge()
	c.Kind = KindCounter
	c.Max = math.Inf(1)
	c.MaxStep = math.Inf(1)
	return c
}

type harness struct {
	t   *testing.T
	f   *Filter
	out []Record
}

func newH(t *testing.T, cfg SeriesConfig) *harness {
	h := &harness{t: t, f: NewFilter(DefaultTable(), 16)}
	h.f.Register(1, cfg)
	return h
}

func (h *harness) sink() Sink { return SinkFunc(func(r *Record) { h.out = append(h.out, *r) }) }

func (h *harness) obs(event, arrival int64, seq *uint64, v float64) uint16 {
	n := len(h.out)
	s := Sample{Series: 1, EventNs: event, ArrivalNs: arrival, Value: v}
	if seq != nil {
		s.HasSeq, s.Seq = true, *seq
	}
	h.f.Observe(&s, h.sink())
	var fl uint16
	for _, r := range h.out[n:] {
		fl |= r.Verdict.Flags
	}
	return fl
}

func (h *harness) tick(now int64) []Record {
	n := len(h.out)
	h.f.Tick(now, h.sink())
	return append([]Record(nil), h.out[n:]...)
}

func (h *harness) clean(t0, n int64, v float64) {
	for k := int64(0); k < n; k++ {
		t := t0 + k*S
		if fl := h.obs(t, t+20*MS, nil, v); fl != 0 {
			h.t.Fatalf("clean sample at %d flagged %#x", t, fl)
		}
	}
}

func seq(q uint64) *uint64 { return &q }

func TestVerdictLayoutAndDecode(t *testing.T) {
	v := Verdict{Confidence: 200, Action: ActionSummarise, Flags: FlagTooRapid | FlagSummarised,
		Suppressed: 0x01020304, LagMs: 0xA0B0C0D0, FormatVersion: 1, Rung: RungSummarise, ThresholdVersion: 0x1234}
	b := v.Bytes()
	want := [16]byte{200, 3, 0x20, 0x08, 4, 3, 2, 1, 0xD0, 0xC0, 0xB0, 0xA0, 1, 2, 0x34, 0x12}
	if b != want {
		t.Fatalf("layout %v", b)
	}
	if d, err := DecodeVerdict(b); err != nil || d != v {
		t.Fatalf("roundtrip %v %v", d, err)
	}
	b[3] = 0x10
	if _, err := DecodeVerdict(b); err != ErrReservedFlags {
		t.Fatal(err)
	}
	b[3] = 0
	b[12] = 2
	if _, err := DecodeVerdict(b); err != ErrUnknownVersion {
		t.Fatal(err)
	}
	b[12] = 1
	b[1] = 5
	if _, err := DecodeVerdict(b); err != ErrBadAction {
		t.Fatal(err)
	}
	b[1] = 0
	b[13] = 4
	if _, err := DecodeVerdict(b); err != ErrBadRung {
		t.Fatal(err)
	}
}

func TestConfidenceSaturates(t *testing.T) {
	p := DefaultPenalties
	cases := map[uint16]uint8{0: 255, FlagSummarised: 255, FlagDelayed: 191, FlagMissing: 0,
		FlagOverflow | FlagCorrupted: 0, FlagTooRapid | FlagUnchecked: 191}
	for f, want := range cases {
		if got := Confidence(f, &p); got != want {
			t.Errorf("confidence(%#x)=%d want %d", f, got, want)
		}
	}
}

func TestSeriesIDIsFNV1a(t *testing.T) {
	if SeriesID("") != 0xcbf29ce484222325 || SeriesID("a") != 0xaf63dc4c8601ec8c {
		t.Fatal("fnv")
	}
}

func TestSketchKeys(t *testing.T) {
	prev, _ := SketchKey(0.001)
	for x := 0.001; x < 1e6; x *= 1.01 {
		k, _ := SketchKey(x)
		if k < prev {
			t.Fatal("not monotone")
		}
		prev = k
		lo := BucketLower(k)
		if !(lo <= x && x < lo*(1+1.0/32)*1.0000001) {
			t.Fatalf("%v %v", x, lo)
		}
	}
	if k, ok := SketchKey(math.Copysign(0, -1)); !ok || k != 0 {
		t.Fatal("-0")
	}
	k2, _ := SketchKey(2)
	km2, _ := SketchKey(-2)
	if km2 != -k2 {
		t.Fatal("negative")
	}
	if _, ok := SketchKey(math.NaN()); ok {
		t.Fatal("nan")
	}
	var s Sketch
	for i := 0; i < 100; i++ {
		s.Add(math.Pow(2, float64(i-50)))
	}
	s.Add(math.Inf(1))
	if s.Len != SketchSlots || s.Total() != 100 {
		t.Fatal("full sketch")
	}
}

func TestCleanStreamPasses(t *testing.T) {
	h := newH(t, gauge())
	h.clean(0, 30, 5)
	for _, r := range h.out {
		if r.Kind != KindSample || r.Verdict.Confidence != 255 || r.Verdict.Action != ActionPass ||
			r.Verdict.LagMs != 20 || r.Verdict.Rung != RungPass {
			t.Fatalf("%+v", r)
		}
	}
}

func TestMissingFromTick(t *testing.T) {
	h := newH(t, gauge())
	h.clean(0, 5, 1)
	if len(h.tick(7*S)) != 0 {
		t.Fatal("early missing")
	}
	m := h.tick(8 * S)
	if len(m) != 1 || m[0].Kind != KindMissing || m[0].TFirstNs != 4*S+20*MS+3*S ||
		m[0].Verdict.Flags != FlagMissing || m[0].Verdict.Confidence != 0 {
		t.Fatalf("%+v", m)
	}
	if len(h.tick(20*S)) != 0 {
		t.Fatal("fired twice")
	}
	if h.obs(21*S, 21*S, nil, 1)&FlagInfrequent == 0 {
		t.Fatal("infrequent")
	}
}

func TestMissingFarFutureOrdering(t *testing.T) {
	f := NewFilter(DefaultTable(), 8)
	for _, id := range []uint64{9, 3, 5} {
		f.Register(id, gauge())
		f.Observe(&Sample{Series: id, Value: 1}, SinkFunc(func(*Record) {}))
	}
	var ids []uint64
	f.Tick(500*S, SinkFunc(func(r *Record) { ids = append(ids, r.Series) }))
	if len(ids) != 3 || ids[0] != 3 || ids[1] != 5 || ids[2] != 9 {
		t.Fatal(ids)
	}
}

func TestOverflow(t *testing.T) {
	h := newH(t, counter())
	h.clean(0, 3, 100)
	if h.obs(3*S, 3*S, nil, 150) != 0 || h.obs(4*S, 4*S, nil, 3)&FlagOverflow == 0 ||
		h.obs(5*S, 5*S, nil, 4) != 0 || h.obs(6*S, 6*S, nil, math.Inf(1))&FlagOverflow == 0 ||
		h.obs(7*S, 7*S, nil, -1)&FlagOverflow == 0 {
		t.Fatal("overflow")
	}
}

func TestCorrupted(t *testing.T) {
	h := newH(t, gauge())
	h.clean(0, 3, 50)
	if h.obs(3*S, 3*S, nil, math.NaN())&FlagCorrupted == 0 || h.obs(4*S, 4*S, nil, 5000)&FlagCorrupted == 0 ||
		h.obs(5*S, 5*S, nil, -1)&FlagCorrupted == 0 || h.obs(6*S, 6*S, nil, 60) != 0 ||
		h.obs(7*S, 7*S, nil, 500)&FlagCorrupted == 0 || h.obs(10*S, 8*S, nil, 500)&FlagCorrupted == 0 {
		t.Fatal("corrupted")
	}
}

func TestOutOfOrder(t *testing.T) {
	h := newH(t, gauge())
	if h.obs(0, 0, seq(1), 1) != 0 || h.obs(S, S, seq(2), 1) != 0 ||
		h.obs(2*S, 2*S, seq(2), 1)&FlagOutOfOrder == 0 || h.obs(S/2, 2*S, seq(9), 1)&FlagOutOfOrder == 0 ||
		h.obs(3*S, 3*S, seq(10), 1) != 0 {
		t.Fatal("ooo")
	}
}

func TestBurstClimbsEveryRung(t *testing.T) {
	h := newH(t, gauge())
	h.clean(0, 3, 5)
	t0 := 10 * S
	var flagged uint16
	for k := int64(0); k < 200; k++ {
		tt := t0 + k*4*MS
		v := 5 + float64(k%7)
		if k%3 == 0 {
			v = 7
		}
		flagged |= h.obs(tt, tt, nil, v)
	}
	if flagged&FlagTooRapid == 0 {
		t.Fatal("too rapid")
	}
	if r, _ := h.f.RungOf(1); r != RungSample {
		t.Fatal(r)
	}
	h.f.Flush(h.sink())
	rungs := map[Rung]bool{}
	total := uint64(0)
	for _, r := range h.out {
		rungs[r.Verdict.Rung] = true
		total += 1 + uint64(r.Verdict.Suppressed)
		if (r.Verdict.Suppressed > 0) != (r.Verdict.Flags&FlagSummarised != 0) {
			t.Fatalf("summarised %+v", r)
		}
	}
	if len(rungs) != 4 || total != 203 {
		t.Fatal(rungs, total)
	}
	last := uint8(3)
	for k := int64(0); k < 4; k++ {
		tt := t0 + (k+1)*S
		h.obs(tt, tt, nil, 5)
		r, _ := h.f.RungOf(1)
		if !(uint8(r)+1 >= last && uint8(r) <= last) {
			t.Fatal("de-escalation")
		}
		last = uint8(r)
	}
	if last != 0 {
		t.Fatal(last)
	}
}

func TestDedupRun(t *testing.T) {
	c := gauge()
	c.Budget = 2
	h := newH(t, c)
	for k := int64(0); k < 8; k++ {
		h.obs(k*100*MS, k*100*MS, nil, 3)
	}
	h.f.Flush(h.sink())
	var runs []Record
	for _, r := range h.out {
		if r.Kind == KindRun {
			runs = append(runs, r)
		}
	}
	if len(runs) != 1 || runs[0].Count != 6 || runs[0].Verdict.Suppressed != 5 || runs[0].Sum != 18 ||
		runs[0].Verdict.Flags&FlagTooRapid == 0 {
		t.Fatalf("%+v", runs)
	}
}

func TestGlobalBudget(t *testing.T) {
	tb := DefaultTable()
	tb.GlobalBudget = 3
	f := NewFilter(tb, 16)
	n := 0
	for id := uint64(0); id < 5; id++ {
		f.Observe(&Sample{Series: id, Value: 1}, SinkFunc(func(r *Record) {
			if r.Verdict.Flags&FlagTooRapid != 0 {
				n++
			}
		}))
	}
	if n != 2 {
		t.Fatal(n)
	}
}

func TestInfrequentAndDelayed(t *testing.T) {
	h := newH(t, gauge())
	h.clean(0, 3, 5)
	if h.obs(5*S, 5*S, nil, 5)&FlagInfrequent == 0 || h.obs(6*S, 9*S, nil, 5)&FlagDelayed == 0 {
		t.Fatal()
	}
	last := h.out[len(h.out)-1]
	if last.Verdict.LagMs != 3000 || last.Verdict.Confidence != 255-64 {
		t.Fatalf("%+v", last)
	}
}

func TestCapFailsOpen(t *testing.T) {
	f := NewFilter(DefaultTable(), 2)
	var out []Record
	for id := uint64(0); id < 4; id++ {
		f.Observe(&Sample{Series: id, Value: 1}, SinkFunc(func(r *Record) { out = append(out, *r) }))
	}
	if len(out) != 4 || out[2].Verdict.Flags != FlagUnchecked || out[3].Verdict.Flags != FlagUnchecked ||
		f.Stats().OverCapSamples != 2 || f.Stats().Series != 2 {
		t.Fatalf("%+v %+v", out, f.Stats())
	}
}

func TestColdRequiredExpired(t *testing.T) {
	tb := DefaultTable()
	tb.ColdMode = ColdRequired
	tb.ColdValidUntilNs = 5 * S
	f := NewFilter(tb, 4)
	var fl []uint16
	for k := int64(0); k < 10; k++ {
		f.Observe(&Sample{Series: 1, EventNs: k * S, ArrivalNs: k * S, Value: 1}, SinkFunc(func(r *Record) { fl = append(fl, r.Verdict.Flags) }))
	}
	for i, x := range fl {
		if (i < 6 && x != 0) || (i >= 6 && x != FlagUnchecked) {
			t.Fatal(fl)
		}
	}
}

func TestSaturatingArithmetic(t *testing.T) {
	if satAdd(math.MaxInt64, 1) != math.MaxInt64 || satAdd(math.MinInt64, -1) != math.MinInt64 ||
		satSub(math.MinInt64, 1) != math.MinInt64 || satSub(math.MaxInt64, -1) != math.MaxInt64 ||
		satMul(math.MaxInt64, 2) != math.MaxInt64 || satMul(math.MinInt64, -1) != math.MaxInt64 ||
		satMul(-3, math.MaxInt64) != math.MinInt64 || satMul(-3, 4) != -12 || satNeg(math.MinInt64) != math.MaxInt64 ||
		floorDiv(-1, 10) != -1 || floorDiv(-10, 10) != -1 || floorDiv(9, 10) != 0 || remEuclid(-1, 1024) != 1023 {
		t.Fatal("arith")
	}
}

func TestFormatF64MatchesRustDebug(t *testing.T) {
	cases := map[float64]string{0: "0.0", 1: "1.0", -2.5: "-2.5", 315466: "315466.0", 1e16: "1e16",
		1e12: "1000000000000.0", 1.5e-5: "1.5e-5", 0.0001: "0.0001", -1.2345e20: "-1.2345e20", 0.1: "0.1",
		math.Inf(1): `"+Inf"`, math.NaN(): `"NaN"`, 5e-324: "5e-324", 1.7976931348623157e308: "1.7976931348623157e308"}
	for v, want := range cases {
		if got := FormatF64(v); got != want {
			t.Errorf("FormatF64(%v)=%s want %s", v, got, want)
		}
	}
	if FormatF64(math.Copysign(0, -1)) != "-0.0" {
		t.Error("-0")
	}
}

// rng is SplitMix64, as in the Rust property test.
type rng uint64

func (r *rng) next() uint64 {
	*r += 0x9E3779B97F4A7C15
	z := uint64(*r)
	z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9
	z = (z ^ (z >> 27)) * 0x94D049BB133111EB
	return z ^ (z >> 31)
}
func (r *rng) below(n uint64) uint64 { return r.next() % n }

// The invariants of the Rust property test (ADR 4 layer 3).
func TestPropertyAccountingAndSoundness(t *testing.T) {
	for seed := uint64(0); seed < 300; seed++ {
		r := rng(seed)
		maxSeries := 1 + int(r.below(6))
		tb := DefaultTable()
		tb.GlobalBudget = 5 + uint32(r.below(50))
		tb.SampleKeep = 1 + uint32(r.below(5))
		f := NewFilter(tb, maxSeries)
		for id := uint64(0); id < 4; id++ {
			c := gauge()
			if id%2 == 1 {
				c = counter()
			}
			c.Budget = uint32(r.below(4))
			f.Register(id, c)
		}
		var out []Record
		sink := SinkFunc(func(x *Record) { out = append(out, *x) })
		now := int64(0)
		samples := uint64(0)
		n := 50 + r.below(800)
		for i := uint64(0); i < n; i++ {
			switch x := r.below(10); {
			case x == 0:
				now += int64(r.below(uint64(5 * S)))
			case x <= 4:
				now += int64(r.below(uint64(10 * MS)))
			default:
				now += int64(r.below(uint64(S)))
			}
			if r.below(8) == 0 {
				f.Tick(now, sink)
				continue
			}
			series := r.below(8)
			var v float64
			switch r.below(12) {
			case 0:
				v = math.NaN()
			case 1:
				v = math.Inf(1)
			case 2:
				v = -5
			case 3:
				v = 1e9
			default:
				v = float64(r.below(4))
			}
			event := now - int64(r.below(uint64(3*S))) + S/2
			s := Sample{Series: series, EventNs: event, ArrivalNs: now, Value: v}
			if r.below(2) == 0 {
				s.HasSeq, s.Seq = true, r.below(1000)
			}
			f.Observe(&s, sink)
			samples++
		}
		f.Flush(sink)
		var represented uint64
		for _, x := range out {
			v := x.Verdict
			if x.Kind != KindMissing {
				represented += 1 + uint64(v.Suppressed)
			}
			if v.Flags&ReservedMask != 0 || v.Confidence != Confidence(v.Flags, &DefaultPenalties) ||
				(v.Suppressed > 0) != (v.Flags&FlagSummarised != 0) ||
				v.Flags&(FlagZeroed|FlagCoordination|FlagDegradation) != 0 ||
				(v.Action == ActionPass) != (v.Flags == 0 && v.Rung == RungPass && x.Kind == KindSample) {
				t.Fatalf("seed %d: invariant broken by %+v", seed, x)
			}
			if d, err := DecodeVerdict(v.Bytes()); err != nil || d != v {
				t.Fatalf("seed %d: verdict does not round-trip", seed)
			}
		}
		if represented != samples {
			t.Fatalf("seed %d: accounting %d != %d", seed, represented, samples)
		}
	}
}

// Observe, Tick and Flush must not allocate (ADR 7), as in the Rust no_alloc test.
func TestNoAllocation(t *testing.T) {
	f := NewFilter(DefaultTable(), 1024)
	for id := uint64(0); id < 64; id++ {
		f.Register(id, gauge())
	}
	n := 0
	sink := SinkFunc(func(*Record) { n++ })
	now := int64(0)
	k := uint64(0)
	allocs := testing.AllocsPerRun(2000, func() {
		k++
		now += 3 * MS
		s := Sample{Series: k % 80, EventNs: now - 20*MS, ArrivalNs: now, Value: float64(k % 5)}
		f.Observe(&s, sink)
		if k%50 == 0 {
			f.Tick(now, sink)
		}
		if k%500 == 0 {
			f.Flush(sink)
		}
	})
	if allocs != 0 {
		t.Fatalf("%v allocations per call", allocs)
	}
	if n == 0 {
		t.Fatal("no records")
	}
}

func BenchmarkObserve100kSeries(b *testing.B) {
	const series = 100_000
	f := NewFilter(DefaultTable(), series)
	for id := uint64(0); id < series; id++ {
		f.Register(id, gauge())
	}
	sink := SinkFunc(func(*Record) {})
	b.ReportAllocs()
	b.ResetTimer()
	for i := 0; i < b.N; i++ {
		t := int64(i) * 10_000 // 100k samples per second: one per series per second
		s := Sample{Series: uint64(i) % series, EventNs: t - 20*MS, ArrivalNs: t, Value: float64(i % 100)}
		f.Observe(&s, sink)
	}
}
