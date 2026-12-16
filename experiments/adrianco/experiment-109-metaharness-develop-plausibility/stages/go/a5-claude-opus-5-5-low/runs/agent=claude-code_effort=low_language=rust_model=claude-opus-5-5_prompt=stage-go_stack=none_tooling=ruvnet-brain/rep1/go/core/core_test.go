package core

import (
	"math"
	"testing"
)

const S = int64(1_000_000_000)
const MS = int64(1_000_000)

func TestVerdictLayout(t *testing.T) {
	v := Verdict{200, ActionSummarise, TooRapid | Summarised, 0x01020304, 0xA0B0C0D0, 1, RungSummarise, 0x1234}
	b := v.Bytes()
	want := [16]byte{200, 3, 0x20, 0x08, 4, 3, 2, 1, 0xD0, 0xC0, 0xB0, 0xA0, 1, 2, 0x34, 0x12}
	if b != want {
		t.Fatalf("%v", b)
	}
	if d, err := DecodeVerdict(b); err != nil || d != v {
		t.Fatal(d, err)
	}
	b[3] = 0x10
	if _, err := DecodeVerdict(b); err != ErrReservedFlags {
		t.Fatal(err)
	}
	b[3], b[12] = 0, 2
	if _, err := DecodeVerdict(b); err != ErrUnknownVersion {
		t.Fatal(err)
	}
	b[12], b[1] = 1, 5
	if _, err := DecodeVerdict(b); err != ErrBadAction {
		t.Fatal(err)
	}
}

func TestConfidence(t *testing.T) {
	p := DefaultPenalties
	for _, c := range []struct {
		f    uint16
		want uint8
	}{{0, 255}, {Summarised, 255}, {Delayed, 191}, {Missing, 0}, {Overflow | Corrupted, 0}, {TooRapid | Unchecked, 191}} {
		if got := Confidence(c.f, &p); got != c.want {
			t.Errorf("flags %x: %d want %d", c.f, got, c.want)
		}
	}
}

func TestSeriesID(t *testing.T) {
	if SeriesID("") != 0xcbf29ce484222325 || SeriesID("a") != 0xaf63dc4c8601ec8c {
		t.Fatal("fnv-1a")
	}
}

func TestSketch(t *testing.T) {
	x := 0.001
	prev, _ := SketchKey(x)
	for x < 1e6 {
		x *= 1.01
		k, _ := SketchKey(x)
		if k < prev {
			t.Fatal("not monotone")
		}
		prev = k
		lo := BucketLower(k)
		if !(lo <= x && x < lo*(1+1.0/32)*1.0000001) {
			t.Fatal(x, lo)
		}
	}
	if _, ok := SketchKey(math.NaN()); ok {
		t.Fatal("nan")
	}
	k0, _ := SketchKey(math.Copysign(0, -1))
	k2, _ := SketchKey(2)
	km, _ := SketchKey(-2)
	if k0 != 0 || km != -k2 {
		t.Fatal("keys")
	}
	var s Sketch
	for i := 0; i < 100; i++ {
		s.Add(math.Pow(2, float64(i-50)))
	}
	s.Add(math.NaN())
	if s.Len != SketchSlots || s.Total() != 100 {
		t.Fatal(s.Len, s.Total())
	}
}

func TestSaturating(t *testing.T) {
	if satMul(math.MinInt64, -1) != math.MaxInt64 || satMul(math.MaxInt64, 2) != math.MaxInt64 ||
		satMul(math.MinInt64, 2) != math.MinInt64 || satMul(-3, 4) != -12 {
		t.Fatal("mul")
	}
	if satAdd(math.MaxInt64, 1) != math.MaxInt64 || satSub(math.MinInt64, 1) != math.MinInt64 ||
		satSub(0, math.MinInt64) != math.MaxInt64 || satNeg(math.MinInt64) != math.MaxInt64 {
		t.Fatal("add/sub")
	}
	if floorDiv(-1, 10) != -1 || floorDiv(-10, 10) != -1 || remEuclid(-1, 1024) != 1023 {
		t.Fatal("div")
	}
}

type h struct {
	f   *Filter
	out []Record
}

func gauge() SeriesConfig {
	return SeriesConfig{Kind: Gauge, ExpectedIntervalNs: S, Min: 0, Max: 1000, MaxStep: 100, MaxLagNs: 2 * S, MaxSkewNs: S}
}

func newH(cfg SeriesConfig) *h {
	x := &h{f: NewFilter(DefaultTable(), 16)}
	x.f.Register(1, cfg)
	return x
}

func (x *h) sink() Sink { return SinkFunc(func(r *Record) { x.out = append(x.out, *r) }) }

func (x *h) obs(ev, arr int64, seq int64, v float64) uint16 {
	n := len(x.out)
	s := Sample{Series: 1, EventNs: ev, ArrivalNs: arr, Value: v}
	if seq >= 0 {
		s.HasSeq, s.Seq = true, uint64(seq)
	}
	x.f.Observe(&s, x.sink())
	var f uint16
	for _, r := range x.out[n:] {
		f |= r.Verdict.Flags
	}
	return f
}

func (x *h) clean(t0, n int64, v float64, tt *testing.T) {
	for k := int64(0); k < n; k++ {
		t := t0 + k*S
		if f := x.obs(t, t+20*MS, -1, v); f != 0 {
			tt.Fatalf("clean sample flagged %x", f)
		}
	}
}

func TestHotHazards(t *testing.T) {
	x := newH(gauge())
	x.clean(0, 5, 1, t)
	if f := x.obs(5*S, 5*S+3*S, -1, 1); f&Delayed == 0 {
		t.Error("delayed")
	}
	if f := x.obs(4*S, 8*S+30*MS, -1, 1); f&OutOfOrder == 0 {
		t.Error("ooo")
	}
	if f := x.obs(6*S, 9*S, -1, math.NaN()); f&Corrupted == 0 {
		t.Error("nan")
	}
	if f := x.obs(7*S, 9*S+1, -1, math.Inf(1)); f&Overflow == 0 {
		t.Error("inf")
	}
	if f := x.obs(8*S, 9*S+2, -1, 500); f&Corrupted == 0 {
		t.Error("step")
	}
	if f := x.obs(30*S, 30*S+20*MS, -1, 500); f&Infrequent == 0 {
		t.Error("infrequent")
	}
	n := len(x.out)
	x.f.Tick(40*S, x.sink())
	if len(x.out) != n+1 || x.out[n].Kind != KindMissing || x.out[n].Verdict.Confidence != 0 {
		t.Error("missing")
	}
	x.f.Tick(50*S, x.sink())
	if len(x.out) != n+1 {
		t.Error("missing fired twice")
	}

	c := newH(SeriesConfig{Kind: Counter, ExpectedIntervalNs: S, Min: 0, Max: math.Inf(1), MaxStep: math.Inf(1), MaxLagNs: 2 * S, MaxSkewNs: S})
	c.clean(0, 3, 100, t)
	if f := c.obs(3*S, 3*S+20*MS, -1, 5); f&Overflow == 0 {
		t.Error("counter wrap")
	}
	if f := c.obs(4*S, 4*S+20*MS, 1, 6); f != 0 {
		t.Error(f)
	}
	if f := c.obs(5*S, 5*S+20*MS, 1, 7); f&OutOfOrder == 0 {
		t.Error("seq repeat")
	}
}

// TestLadderAndAccounting drives a burst through every rung and checks that the
// records account for every sample exactly once and SUMMARISED <=> suppressed > 0.
func TestLadderAndAccounting(t *testing.T) {
	x := newH(gauge()) // budget 4 per 1 s window
	rungs := map[Rung]bool{}
	n := 0
	for w := int64(0); w < 6; w++ {
		per := []int{3, 10, 40, 200, 50, 2}[w]
		for k := 0; k < per; k++ {
			t0 := w*S + int64(k)*(S/int64(per+1))
			x.obs(t0, t0+10*MS, -1, float64(k%3))
			n++
			r, _ := x.f.RungOf(1)
			rungs[r] = true
		}
	}
	x.f.Flush(x.sink())
	if len(rungs) != 4 {
		t.Fatalf("rungs reached %v", rungs)
	}
	total := 0
	for _, r := range x.out {
		if r.Kind == KindMissing {
			continue
		}
		total += 1 + int(r.Verdict.Suppressed)
		if (r.Verdict.Flags&Summarised != 0) != (r.Verdict.Suppressed > 0) {
			t.Fatal("summarised flag")
		}
		if r.Verdict.Flags&(Zeroed|Coordination|Degradation) != 0 {
			t.Fatal("hot path set cold flag")
		}
		if r.Verdict.Confidence != Confidence(r.Verdict.Flags, &DefaultPenalties) {
			t.Fatal("confidence")
		}
	}
	if total != n {
		t.Fatalf("accounted %d of %d samples", total, n)
	}
}

func TestCardinalityCapFailsOpen(t *testing.T) {
	f := NewFilter(DefaultTable(), 2)
	var out []Record
	sk := SinkFunc(func(r *Record) { out = append(out, *r) })
	for id := uint64(1); id <= 3; id++ {
		f.Observe(&Sample{Series: id, EventNs: 0, ArrivalNs: 0, Value: 1}, sk)
	}
	if out[2].Verdict.Flags != Unchecked || out[2].Verdict.Action != ActionAnnotate || f.Stats().OverCapSamples != 1 || f.Contains(3) {
		t.Fatal(out[2], f.Stats())
	}
}

func TestColdExpiry(t *testing.T) {
	tb := DefaultTable()
	tb.ColdMode, tb.ColdValidUntilNs = ColdRequired, 5*S
	f := NewFilter(tb, 4)
	var last Record
	sk := SinkFunc(func(r *Record) { last = *r })
	f.Observe(&Sample{Series: 1, EventNs: 4 * S, ArrivalNs: 4 * S, Value: 1}, sk)
	if last.Verdict.Flags != 0 {
		t.Fatal("unexpired")
	}
	f.Observe(&Sample{Series: 1, EventNs: 6 * S, ArrivalNs: 6 * S, Value: 1}, sk)
	if last.Verdict.Flags != Unchecked {
		t.Fatal("expired")
	}
}

type nopSink struct{ n int }

func (s *nopSink) Emit(*Record) { s.n++ }

// TestNoAllocation: Observe, Tick and Flush allocate nothing after construction (ADR 7).
func TestNoAllocation(t *testing.T) {
	f := NewFilter(DefaultTable(), 1000)
	sink := &nopSink{}
	var tm int64
	allocs := testing.AllocsPerRun(20, func() {
		for i := 0; i < 5000; i++ {
			tm += 3 * MS
			s := Sample{Series: uint64(i % 1000), EventNs: tm, ArrivalNs: tm + 20*MS, Value: float64(i % 7)}
			f.Observe(&s, sink)
			if i%100 == 0 {
				f.Tick(tm, sink)
			}
		}
		f.Tick(tm+100*S, sink)
		f.Flush(sink)
	})
	if allocs != 0 {
		t.Fatalf("%v allocations per run", allocs)
	}
	if sink.n == 0 {
		t.Fatal("no records")
	}
}

func BenchmarkObserve100kSeries(b *testing.B) {
	const n = 100_000
	f := NewFilter(DefaultTable(), n)
	sink := &nopSink{}
	b.ResetTimer()
	for i := 0; i < b.N; i++ {
		tm := int64(i) * 100_000
		s := Sample{Series: uint64(i % n), EventNs: tm, ArrivalNs: tm + 20*MS, Value: float64(i & 15)}
		f.Observe(&s, sink)
	}
}
