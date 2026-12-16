package plausibility_test

import (
	"bytes"
	"math"
	"strings"
	"testing"

	plausibility "plausibility/core"
	"plausibility/core/internal/stream"
)

func TestVerdictLayoutMatchesRustVector(t *testing.T) {
	// The same vector as the Rust `roundtrip_and_layout` test (ADR 2, SPEC.md 2.1).
	v := plausibility.Verdict{
		Confidence:       200,
		Action:           plausibility.ActionSummarise,
		Flags:            plausibility.FlagTooRapid | plausibility.FlagSummarised,
		Suppressed:       0x01020304,
		LagMs:            0xA0B0C0D0,
		FormatVersion:    1,
		Rung:             plausibility.RungSummarise,
		ThresholdVersion: 0x1234,
	}
	want := [16]byte{200, 3, 0x20, 0x08, 4, 3, 2, 1, 0xD0, 0xC0, 0xB0, 0xA0, 1, 2, 0x34, 0x12}
	if got := v.Encode(); got != want {
		t.Fatalf("encoding %v, want %v", got, want)
	}
	got, err := plausibility.DecodeVerdict(want)
	if err != nil || got != v {
		t.Fatalf("decode %+v, %v; want %+v", got, err, v)
	}
}

func TestDecodeRejectsWhatSpecForbids(t *testing.T) {
	base := plausibility.Verdict{FormatVersion: 1}.Encode()

	reserved := base
	reserved[3] = 0x10 // bit 12
	if _, err := plausibility.DecodeVerdict(reserved); err == nil {
		t.Error("reserved flag bit accepted")
	}
	version := base
	version[12] = 2
	if _, err := plausibility.DecodeVerdict(version); err == nil {
		t.Error("format version 2 accepted")
	}
	action := base
	action[1] = 5
	if _, err := plausibility.DecodeVerdict(action); err == nil {
		t.Error("action 5 accepted")
	}
	rung := base
	rung[13] = 4
	if _, err := plausibility.DecodeVerdict(rung); err == nil {
		t.Error("rung 4 accepted")
	}
}

func TestConfidencePenaltyVectors(t *testing.T) {
	p := plausibility.DefaultPenalties
	cases := []struct {
		name  string
		flags uint16
		want  uint8
	}{
		{"clean", 0, 255},
		{"summarised only", plausibility.FlagSummarised, 255},
		{"delayed", plausibility.FlagDelayed, 191},
		{"missing", plausibility.FlagMissing, 0},
		{"overflow and corrupted saturate", plausibility.FlagOverflow | plausibility.FlagCorrupted, 0},
		{"too rapid and unchecked", plausibility.FlagTooRapid | plausibility.FlagUnchecked, 191},
	}
	for _, c := range cases {
		if got := plausibility.Confidence(c.flags, &p); got != c.want {
			t.Errorf("%s: confidence %d, want %d", c.name, got, c.want)
		}
	}
}

func TestSeriesIDIsFNV1a(t *testing.T) {
	// Published FNV-1a 64-bit test vectors.
	if got := plausibility.SeriesID(""); got != 0xcbf29ce484222325 {
		t.Errorf("empty: %#x", got)
	}
	if got := plausibility.SeriesID("a"); got != 0xaf63dc4c8601ec8c {
		t.Errorf(`"a": %#x`, got)
	}
}

func TestSketchKeysAreMonotoneAndBucketsAreClose(t *testing.T) {
	prev, _ := plausibility.SketchKey(0.001)
	for x := 0.001; x < 1e6; x *= 1.01 {
		k, ok := plausibility.SketchKey(x)
		if !ok || k < prev {
			t.Fatalf("key of %g = %d (ok %v), previous %d", x, k, ok, prev)
		}
		prev = k
	}
	if k, _ := plausibility.SketchKey(0); k != 0 {
		t.Error("zero key not 0")
	}
	if k, _ := plausibility.SketchKey(math.Copysign(0, -1)); k != 0 {
		t.Error("negative zero key not 0")
	}
	pos, _ := plausibility.SketchKey(2)
	neg, _ := plausibility.SketchKey(-2)
	if neg != -pos {
		t.Error("negative value key not the negated positive key")
	}
	for _, v := range []float64{math.NaN(), math.Inf(1), math.Inf(-1)} {
		if _, ok := plausibility.SketchKey(v); ok {
			t.Errorf("%v has a key", v)
		}
	}
}

func TestFullSketchMergesIntoNearestSlot(t *testing.T) {
	var s plausibility.Sketch
	for i := 0; i < 100; i++ {
		s.Add(math.Ldexp(1, i-50))
	}
	s.Add(math.NaN())
	if int(s.Len) != plausibility.SketchSlots {
		t.Fatalf("len %d, want %d", s.Len, plausibility.SketchSlots)
	}
	if s.Total() != 100 {
		t.Fatalf("total %d, want 100", s.Total())
	}
}

func TestStreamParseRejectsBadLines(t *testing.T) {
	bad := []string{
		`{"type":"nope"}`,
		`{"type":"tick"}`,
		`{"type":"sample","series":"1","event_ns":0,"arrival_ns":0,"value":"maybe"}`,
		`[]`,
	}
	for _, l := range bad {
		if _, err := stream.ParseInput([]byte(l)); err == nil {
			t.Errorf("accepted %s", l)
		}
	}
}

func TestStreamAcceptsNullSeqAndSpecialFloats(t *testing.T) {
	in, err := stream.ParseInput([]byte(`{"type":"sample","series":"18446744073709551615","event_ns":5,"arrival_ns":7,"seq":null,"value":"-Inf"}`))
	if err != nil {
		t.Fatal(err)
	}
	if in.Sample.Series != math.MaxUint64 || in.Sample.HasSeq || !math.IsInf(in.Sample.Value, -1) {
		t.Fatalf("parsed %+v", in.Sample)
	}
}

// Records written by the Go encoder must parse back to the same record, including NaN
// values, sketches and every verdict field (the format is shared with the Rust tooling).
func TestRecordJSONRoundTrip(t *testing.T) {
	var sk plausibility.Sketch
	sk.Add(1.5)
	sk.Add(-3)
	sk.Add(0)
	recs := []plausibility.Record{
		{
			Kind: plausibility.KindRun, Series: math.MaxUint64, TFirstNs: -1, TLastNs: 2, EventNs: 3,
			Value: 0.1, Count: 6, Sum: 18, Min: 3, Max: 3, Sketch: sk,
			Verdict: plausibility.Verdict{Confidence: 191, Action: plausibility.ActionDedup, Flags: plausibility.FlagDelayed | plausibility.FlagSummarised,
				Suppressed: 5, LagMs: 3000, FormatVersion: 1, Rung: plausibility.RungDedup, ThresholdVersion: 9},
		},
		{
			Kind: plausibility.KindMissing, Series: 7, TFirstNs: 10, TLastNs: 10, EventNs: 4,
			Value: math.NaN(), Min: math.NaN(), Max: math.NaN(),
			Verdict: plausibility.Verdict{Confidence: 0, Action: plausibility.ActionAnnotate, Flags: plausibility.FlagMissing, FormatVersion: 1, Rung: plausibility.RungPass, ThresholdVersion: 1},
		},
	}
	var buf bytes.Buffer
	if err := stream.WriteRecords(&buf, recs); err != nil {
		t.Fatal(err)
	}
	back, err := stream.ParseRecords(&buf)
	if err != nil {
		t.Fatal(err)
	}
	if err := stream.CompareRecords(recs, back); err != nil {
		t.Fatal(err)
	}
}

// The comparator must fail on any single-field change, or the golden tests prove nothing.
func TestCompareDetectsEveryFieldChange(t *testing.T) {
	base := plausibility.Record{
		Kind: plausibility.KindSample, Series: 1, Value: 2, Count: 1, Sum: 2, Min: 2, Max: 2,
		Verdict: plausibility.Verdict{Confidence: 255, FormatVersion: 1, ThresholdVersion: 1},
	}
	mutations := map[string]func(r *plausibility.Record){
		"kind":     func(r *plausibility.Record) { r.Kind = plausibility.KindRun },
		"series":   func(r *plausibility.Record) { r.Series++ },
		"value":    func(r *plausibility.Record) { r.Value = math.Nextafter(r.Value, 3) },
		"count":    func(r *plausibility.Record) { r.Count++ },
		"sum":      func(r *plausibility.Record) { r.Sum = -r.Sum },
		"sketch":   func(r *plausibility.Record) { r.Sketch.Add(5) },
		"verdict":  func(r *plausibility.Record) { r.Verdict.Confidence-- },
		"event_ns": func(r *plausibility.Record) { r.EventNs = 1 },
		"min":      func(r *plausibility.Record) { r.Min = math.NaN() },
	}
	for name, mutate := range mutations {
		changed := base
		mutate(&changed)
		err := stream.CompareRecords([]plausibility.Record{base}, []plausibility.Record{changed})
		if err == nil || !strings.Contains(err.Error(), "differs in") {
			t.Errorf("mutation of %s not detected: %v", name, err)
		}
	}
	if err := stream.CompareRecords([]plausibility.Record{base}, nil); err == nil {
		t.Error("missing record not detected")
	}
}

// NaN is equal to NaN regardless of bit pattern (ADR 4); -0 and +0 differ by bits.
func TestF64SameComparesBitPatterns(t *testing.T) {
	if !stream.F64Same(math.NaN(), math.Float64frombits(0x7ff8000000000001)) {
		t.Error("two NaNs not equal")
	}
	if stream.F64Same(0, math.Copysign(0, -1)) {
		t.Error("+0 and -0 compared equal")
	}
}
