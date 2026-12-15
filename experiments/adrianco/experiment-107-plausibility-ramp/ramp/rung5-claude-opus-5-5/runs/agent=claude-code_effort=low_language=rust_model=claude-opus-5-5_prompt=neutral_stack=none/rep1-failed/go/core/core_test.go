package core

import (
	"math"
	"testing"
)

func TestVerdictLayout(t *testing.T) {
	v := Verdict{7, ActSummarise, 0x0801, 0x01020304, 0x0A0B0C0D, 1, RungSummarise, 0x1234}
	want := [16]byte{7, 3, 0x01, 0x08, 4, 3, 2, 1, 0x0D, 0x0C, 0x0B, 0x0A, 1, 2, 0x34, 0x12}
	if v.Bytes() != want {
		t.Fatalf("%v", v.Bytes())
	}
	back, ok := ParseVerdict(want)
	if !ok || back != v {
		t.Fatal("roundtrip")
	}
	bad := want
	bad[3] = 0x10
	if _, ok := ParseVerdict(bad); ok {
		t.Fatal("reserved bit accepted")
	}
}

func TestConfidenceAndLadder(t *testing.T) {
	if Confidence(0) != 255 || Confidence(Missing) != 0 || Confidence(Delayed|OutOfOrder) != 115 || Confidence(AllFlags) != 0 {
		t.Fatal("confidence")
	}
	cases := []struct {
		c, b uint32
		r    Rung
	}{{10, 10, RungPass}, {11, 10, RungDedup}, {41, 10, RungSummarise}, {161, 10, RungSample}, {math.MaxUint32, math.MaxUint32, RungPass}}
	for _, c := range cases {
		if LadderTarget(c.c, c.b) != c.r {
			t.Fatalf("%v", c)
		}
	}
}

func TestSaturating(t *testing.T) {
	if satAdd(math.MaxInt64, 1) != math.MaxInt64 || satAdd(math.MinInt64, -1) != math.MinInt64 || satSub(math.MinInt64, 1) != math.MinInt64 || satSub(math.MaxInt64, -1) != math.MaxInt64 {
		t.Fatal("add/sub")
	}
	if satMul(math.MaxInt64, 2) != math.MaxInt64 || satMul(math.MinInt64, -1) != math.MaxInt64 || satMul(-3, math.MaxInt64) != math.MinInt64 || satMul(-3, 4) != -12 {
		t.Fatal("mul")
	}
	if floorDiv(-1, 1000) != -1 || floorDiv(-1000, 1000) != -1 || floorDiv(999, 1000) != 0 {
		t.Fatal("floorDiv")
	}
}

func TestChecks(t *testing.T) {
	f := New(DefaultParams())
	f.Configure(1, SeriesConfig{IntervalNs: 1e9, MaxLagNs: 2e9, Min: 0, Max: 100, MaxStep: 10, Budget: 10})
	var got []uint16
	sink := func(o *Output) { got = append(got, o.Verdict.Flags) }
	for i, v := range []float64{50, math.NaN(), 200, 75, math.Inf(1)} {
		f.Observe(&Sample{1, int64(i) * 1e9, int64(i)*1e9 + 1e7, 0, v}, sink)
	}
	want := []uint16{0, Corrupted, Corrupted, Corrupted, Overflow}
	for i := range want {
		if got[i] != want[i] {
			t.Fatalf("%d: %v", i, got)
		}
	}
	got = nil
	f.Tick(10e9, func(o *Output) { got = append(got, o.Verdict.Flags) })
	if len(got) != 1 || got[0] != Missing {
		t.Fatalf("missing: %v", got)
	}
}

func TestNoAllocationPerSample(t *testing.T) {
	f := New(DefaultParams())
	n := 0
	sink := func(o *Output) { n++ }
	var i int64
	allocs := testing.AllocsPerRun(10000, func() {
		i++
		f.Observe(&Sample{uint64(i % 100), i * 1e7, i*1e7 + 5e6, 0, float64(i % 3)}, sink)
	})
	if allocs != 0 {
		t.Fatalf("allocs per sample = %v", allocs)
	}
}

func BenchmarkObserve(b *testing.B) {
	p := DefaultParams()
	p.Default.Budget = 1000
	f := New(p)
	sink := func(o *Output) {}
	for i := 0; i < b.N; i++ {
		t := int64(i/4096)*1e9 + int64(i%4096)
		f.Observe(&Sample{uint64(i % 4096), t, t + 5e6, 0, float64(i % 7)}, sink)
	}
}
