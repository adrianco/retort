package core

import (
	"bytes"
	"math"
	"testing"
)

// The layout test uses the same bytes as the Rust `roundtrip_and_layout` test.
func TestVerdictLayoutMatchesRust(t *testing.T) {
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
	if got := v.Encode(); got != want {
		t.Fatalf("encode = %v, want %v", got, want)
	}
	back, err := DecodeVerdict(want)
	if err != nil || back != v {
		t.Fatalf("decode = %+v, %v; want %+v", back, err, v)
	}
}

func TestDecodeRejects(t *testing.T) {
	base := Verdict{Confidence: 1, FormatVersion: 1}.Encode()
	b := base
	b[3] = 0x10
	if _, err := DecodeVerdict(b); err != ErrReservedFlags {
		t.Errorf("reserved flag: got %v", err)
	}
	b = base
	b[12] = 2
	if _, err := DecodeVerdict(b); err != ErrUnknownVersion {
		t.Errorf("version: got %v", err)
	}
	b = base
	b[1] = 5
	if _, err := DecodeVerdict(b); err != ErrBadAction {
		t.Errorf("action: got %v", err)
	}
	b = base
	b[13] = 4
	if _, err := DecodeVerdict(b); err != ErrBadRung {
		t.Errorf("rung: got %v", err)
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
			t.Errorf("Confidence(%#x) = %d, want %d", c.f, got, c.want)
		}
	}
}

func TestSketchKeys(t *testing.T) {
	prev, _ := SketchKey(0.001)
	for x := 0.001; x < 1e6; x *= 1.01 {
		k, ok := SketchKey(x)
		if !ok || k < prev {
			t.Fatalf("key(%g) = %d, %v; prev %d", x, k, ok, prev)
		}
		prev = k
	}
	if k, _ := SketchKey(math.Copysign(0, -1)); k != 0 {
		t.Errorf("-0 key = %d", k)
	}
	if k, _ := SketchKey(-2); k != -func() int32 { k, _ := SketchKey(2); return k }() {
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
		t.Error("satMul MinInt64")
	}
	if satNeg(math.MinInt64) != math.MaxInt64 {
		t.Error("satNeg")
	}
	if floorDiv(-1, 1_000) != -1 || floorDiv(-1000, 1000) != -1 || floorDiv(1, 1000) != 0 {
		t.Error("floorDiv")
	}
	if lagMsOf(-5) != 0 || lagMsOf(2_500_000) != 2 || lagMsOf(math.MaxInt64) != math.MaxUint32 {
		t.Error("lagMsOf")
	}
}

func TestFormatF64RoundTrip(t *testing.T) {
	for _, v := range []float64{0, math.Copysign(0, -1), 1, 0.1, 1e-300, 1e300, math.MaxFloat64, math.SmallestNonzeroFloat64} {
		rec := Record{Kind: KindSampleRecord, Value: v, Sum: v, Min: v, Max: v}
		back, err := ParseRecord([]byte(RecordJSON(&rec)))
		if err != nil {
			t.Fatal(err)
		}
		if !f64Same(back.Value, v) {
			t.Errorf("round trip of %g gave %g", v, back.Value)
		}
	}
	nan := Record{Kind: KindMissing, Value: math.NaN(), Min: math.NaN(), Max: math.NaN()}
	back, _ := ParseRecord([]byte(RecordJSON(&nan)))
	if !math.IsNaN(back.Value) {
		t.Error("NaN not preserved")
	}
	var buf bytes.Buffer
	buf.WriteString(FormatF64(math.Inf(-1)))
	if buf.String() != `"-Inf"` {
		t.Errorf("-Inf encodes as %s", buf.String())
	}
}
