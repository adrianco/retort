package core

import (
	"math"
	"testing"
)

func TestVerdictBytesAndConfidence(t *testing.T) {
	v := Verdict{Confidence: 7, Action: DEDUP, Flags: CORRUPT | SUMMARISED, Suppressed: 0xDEADBEEF, LagMs: 0x01020304, FormatVersion: FormatVersion, Rung: 2, ThresholdVersion: 0xABCD}
	b := v.ToBytes()
	if b[0] != 7 || b[1] != 2 || b[12] != 1 || b[13] != 2 {
		t.Fatalf("bytes %v", b)
	}
	if got := FromBytes(b); got != v {
		t.Fatalf("roundtrip %+v != %+v", got, v)
	}
	if ConfidenceFor(0) != 255 || ConfidenceFor(MISSING) != 0 || ConfidenceFor(SUMMARISED) != 255 || ConfidenceFor(TOO_RAPID) != 215 || ConfidenceFor(HazardMask|UNCHECKED) != 0 {
		t.Fatal("confidence")
	}
}

func TestSketch(t *testing.T) {
	s := NewSketch()
	for i := 1; i <= 1000; i++ {
		s.Add(float64(i), 1)
	}
	s.Add(math.NaN(), 1)
	s.Add(math.Inf(1), 1)
	if s.Total() != 1000 || s.Len() > SketchBuckets {
		t.Fatalf("total %d len %d", s.Total(), s.Len())
	}
	// collapse keeps total
	s2 := NewSketch()
	for e := 0; e < 40; e++ {
		s2.Add(math.Pow(2, float64(e)), 3)
	}
	if s2.Total() != 120 || s2.Len() != SketchBuckets {
		t.Fatalf("collapse total %d len %d", s2.Total(), s2.Len())
	}
	if v, ok := s.Quantile(0.5); !ok || v <= 0 {
		t.Fatalf("quantile %v %v", v, ok)
	}
	if _, ok := NewSketch().Quantile(0.5); ok {
		t.Fatal("empty quantile")
	}
	if rep := SketchBucketValue(SketchKeyOf(3.7)); math.Abs((rep-3.7)/3.7) > 0.032 {
		t.Fatalf("rep %v", rep)
	}
}

func TestConfig(t *testing.T) {
	tb := NewTableBuilder(1)
	tb.Default.Budget = 5
	cls := DefaultSeriesConfig()
	cls.Budget = 6
	tb.Classes[7] = cls
	tb.Members[10] = 7
	sc := DefaultSeriesConfig()
	sc.Budget = 8
	tb.Series[10] = sc
	tb.Members[11] = 7
	tab, err := tb.Build()
	if err != nil {
		t.Fatal(err)
	}
	if tab.ConfigFor(10).Budget != 8 || tab.ConfigFor(11).Budget != 6 || tab.ConfigFor(12).Budget != 5 {
		t.Fatal("resolution")
	}
	bad := NewTableBuilder(1)
	bad.Params.WindowNs = 0
	if _, err := bad.Build(); err == nil {
		t.Fatal("expected error")
	}
	// cluster reps
	cb := NewTableBuilder(1)
	cb.Clusters[30] = 1
	cb.Clusters[20] = 1
	cb.Clusters[25] = 1
	cb.Clusters[99] = 2
	ct, err := cb.Build()
	if err != nil {
		t.Fatal(err)
	}
	if ct.RepOf(30) != 20 || ct.RepOf(25) != 20 || ct.RepOf(20) != 20 || ct.RepOf(99) != 99 || ct.RepOf(5) != 5 {
		t.Fatal("reps")
	}
}
