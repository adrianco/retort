package core

import (
	"math"
	"testing"
)

const sec = int64(1_000_000_000)

func smp(id, seq uint64, t int64, v float64) Sample {
	return Sample{Series: id, Seq: seq, EventNs: t, ArrivalNs: t + 10_000_000, Value: v}
}

func collect(f *Filter, ss []Sample) []Record {
	var out []Record
	for i := range ss {
		f.Observe(&ss[i], func(r *Record) { out = append(out, *r) })
	}
	return out
}

func TestVerdictBytes(t *testing.T) {
	v := Verdict{200, ActionSummarise, Delayed | Summarised, 0xDEADBEEF, 1234, 1, 2, 7}
	b := v.Bytes()
	if b[0] != 200 || b[1] != 3 {
		t.Fatal(b)
	}
	back, ok := VerdictFromBytes(b)
	if !ok || back != v {
		t.Fatal(back)
	}
	b[3] |= 0x10
	if _, ok := VerdictFromBytes(b); ok {
		t.Fatal("reserved bit accepted")
	}
}

func TestConfidence(t *testing.T) {
	if Confidence(0) != 255 || Confidence(Unchecked) != 239 || Confidence(Missing) != 0 || Confidence(TooRapid|Delayed) != 159 {
		t.Fatal("penalties")
	}
}

func TestValueHazards(t *testing.T) {
	f := New(DefaultConfig())
	var ss []Sample
	for i := uint64(1); i <= 5; i++ {
		ss = append(ss, smp(1, i, int64(i)*sec, 10))
	}
	ss = append(ss, smp(1, 6, 6*sec, math.NaN()), smp(1, 7, 7*sec, math.Inf(1)))
	c1 := smp(2, 1, sec, 100)
	c1.Kind = Counter
	c2 := smp(2, 2, 2*sec, 50)
	c2.Kind = Counter
	ss = append(ss, c1, c2)
	out := collect(f, ss)
	if out[5].Verdict.Flags&Corrupted == 0 || out[6].Verdict.Flags&Overflowed == 0 || out[8].Verdict.Flags&Overflowed == 0 {
		t.Fatalf("%+v", out)
	}
}

func TestLadderAccounting(t *testing.T) {
	f := New(DefaultConfig())
	var ss []Sample
	for i := 0; i < 300; i++ {
		ss = append(ss, smp(1, uint64(i+1), int64(i)*1_000_000, float64(i/10)))
	}
	out := collect(f, ss)
	f.Flush(func(r *Record) { out = append(out, *r) })
	total := 0
	rungs := map[uint8]bool{}
	for _, r := range out {
		total += int(r.Count)
		rungs[r.Verdict.Rung] = true
		if r.Count != r.Verdict.Suppressed+1 {
			t.Fatal("count")
		}
	}
	if total != 300 || len(rungs) != 4 {
		t.Fatal(total, rungs)
	}
}

func TestCardinalityCap(t *testing.T) {
	cfg := DefaultConfig()
	cfg.MaxSeries = 2
	f := New(cfg)
	var ss []Sample
	for i := uint64(0); i < 5; i++ {
		ss = append(ss, smp(100+i, 1, sec, 1))
	}
	out := collect(f, ss)
	if len(out) != 5 || f.Stats().UncheckedOverCap != 3 || out[4].Verdict.Flags&Unchecked == 0 {
		t.Fatal(out)
	}
}

func TestSaturatingArithmetic(t *testing.T) {
	if satMul(math.MaxInt64, 2) != math.MaxInt64 || satMul(math.MinInt64, 2) != math.MinInt64 ||
		satSub(0, math.MinInt64) != math.MaxInt64 || satAdd(math.MaxInt64, 1) != math.MaxInt64 ||
		divEuclid(-1, 10) != -1 || divEuclid(10, 10) != 1 {
		t.Fatal("saturation")
	}
}

func TestNoAllocPerSample(t *testing.T) {
	f := New(DefaultConfig())
	s := smp(1, 1, sec, 1)
	sink := func(*Record) {}
	allocs := testing.AllocsPerRun(1000, func() {
		s.Seq++
		s.EventNs += sec
		s.ArrivalNs += sec
		f.Observe(&s, sink)
	})
	if allocs != 0 {
		t.Fatalf("allocs per sample: %v", allocs)
	}
}

func BenchmarkObserve(b *testing.B) {
	f := New(DefaultConfig())
	sink := func(*Record) {}
	s := smp(1, 1, sec, 1)
	for i := 0; i < b.N; i++ {
		s.Series = uint64(i % 1000)
		s.Seq++
		s.EventNs += 1_000_000
		s.ArrivalNs += 1_000_000
		f.Observe(&s, sink)
	}
}
