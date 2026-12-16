package core

import (
	"math"
	"strings"
	"testing"
)

func collect() (Sink, *[]Record) {
	var out []Record
	return func(r *Record) { out = append(out, *r) }, &out
}

func TestVerdictRoundTripAndReject(t *testing.T) {
	v := Verdict{Confidence: 191, Action: ActionAnnotate, Flags: FlagDelayed, Suppressed: 7, LagMs: 5000,
		FormatVersion: 1, Rung: RungDedup, ThresholdVersion: 3}
	b := v.Bytes()
	if b[0] != 191 || b[1] != 1 || b[2] != 0x80 || b[4] != 7 || b[12] != 1 || b[13] != 1 || b[14] != 3 {
		t.Fatalf("layout %v", b)
	}
	got, err := VerdictFromBytes(b)
	if err != nil || got != v {
		t.Fatalf("roundtrip %v %v", got, err)
	}
	for _, mut := range []func(*[16]byte){
		func(b *[16]byte) { b[12] = 2 }, func(b *[16]byte) { b[3] = 0x10 },
		func(b *[16]byte) { b[1] = 5 }, func(b *[16]byte) { b[13] = 4 },
	} {
		c := b
		mut(&c)
		if _, err := VerdictFromBytes(c); err == nil {
			t.Fatal("should reject")
		}
	}
}

func TestConfidence(t *testing.T) {
	p := DefaultPenalties
	if ComputeConfidence(0, &p) != 255 || ComputeConfidence(FlagDelayed, &p) != 191 ||
		ComputeConfidence(FlagMissing, &p) != 0 || ComputeConfidence(FlagOverflow|FlagCorrupted, &p) != 0 {
		t.Fatal("confidence")
	}
}

func TestSketchKeys(t *testing.T) {
	if k, _ := SketchKey(0); k != 0 {
		t.Fatal()
	}
	if k, _ := SketchKey(math.Copysign(0, -1)); k != 0 {
		t.Fatal()
	}
	a, _ := SketchKey(2)
	b, _ := SketchKey(-2)
	if a != -b || a <= 0 {
		t.Fatal()
	}
	if _, ok := SketchKey(math.NaN()); ok {
		t.Fatal()
	}
	var s Sketch
	for i := 0; i < 100; i++ {
		s.Add(math.Ldexp(1, i-50))
	}
	s.Add(math.Inf(1))
	var tot uint32
	for i := 0; i < int(s.Len); i++ {
		tot += s.Counts[i]
	}
	if s.Len != SketchSlots || tot != 100 {
		t.Fatalf("len %d total %d", s.Len, tot)
	}
}

func counterCfg() SeriesConfig {
	c := DefaultSeriesConfig()
	c.Kind = KindCounter
	c.ExpectedIntervalNs = 1_000_000_000
	return c
}

func TestHazards(t *testing.T) {
	f := NewFilter(DefaultTable(), 8)
	f.Register(1, counterCfg())
	sink, out := collect()
	obs := func(ev, arr int64, seq uint64, v float64) {
		f.Observe(&Sample{Series: 1, EventNs: ev, ArrivalNs: arr, HasSeq: true, Seq: seq, Value: v}, sink)
	}
	const s = int64(1_000_000_000)
	obs(0, 10_000_000, 1, 10)
	obs(s, s+10_000_000, 2, 5)       // counter decrease: overflow
	obs(2*s, 2*s+5*s, 3, 6)          // delayed 5 s
	obs(3*s, 3*s+10_000_000, 3, 7)   // seq repeat: out of order
	obs(10*s, 10*s+10_000_000, 9, 8) // infrequent
	obs(11*s, 11*s+10_000_000, 10, math.NaN())
	want := []uint16{0, FlagOverflow, FlagDelayed, FlagOutOfOrder, FlagInfrequent, FlagCorrupted}
	if len(*out) != len(want) {
		t.Fatalf("got %d records", len(*out))
	}
	for i, w := range want {
		if (*out)[i].Verdict.Flags != w {
			t.Errorf("record %d flags %#x want %#x", i, (*out)[i].Verdict.Flags, w)
		}
	}
	if (*out)[2].Verdict.LagMs != 5000 || (*out)[0].Verdict.Action != ActionPass || (*out)[1].Verdict.Action != ActionAnnotate {
		t.Fatal("lag/action")
	}
}

func TestMissingFiresOnce(t *testing.T) {
	f := NewFilter(DefaultTable(), 8)
	f.Register(1, counterCfg())
	sink, out := collect()
	f.Observe(&Sample{Series: 1, EventNs: 0, ArrivalNs: 0, Value: 1}, sink)
	f.Tick(2_900_000_000, sink)
	f.Tick(3_000_000_000, sink)
	f.Tick(9_000_000_000, sink)
	if len(*out) != 2 || (*out)[1].Kind != KindMissing || (*out)[1].Verdict.Flags != FlagMissing || (*out)[1].Verdict.Confidence != 0 {
		t.Fatalf("%+v", *out)
	}
}

func TestLadderAndAccounting(t *testing.T) {
	f := NewFilter(DefaultTable(), 8)
	cfg := counterCfg()
	cfg.Budget = 10
	f.Register(1, cfg)
	var total uint64
	var seenRung [4]bool
	sink := func(r *Record) {
		if r.Kind != KindMissing {
			total += 1 + uint64(r.Verdict.Suppressed)
		}
		seenRung[r.Verdict.Rung] = true
		if (r.Verdict.Suppressed > 0) != (r.Verdict.Flags&FlagSummarised != 0) {
			t.Fatalf("SUMMARISED mismatch %+v", r.Verdict)
		}
	}
	const n = 1000
	for i := 0; i < n; i++ { // 1000 samples in one window, budget 10 -> sample rung
		ts := int64(i) * 100_000
		f.Observe(&Sample{Series: 1, EventNs: ts, ArrivalNs: ts, Value: float64(i / 3)}, sink)
	}
	f.Flush(sink)
	if total != n {
		t.Fatalf("accounted %d of %d", total, n)
	}
	for r, ok := range seenRung {
		if !ok {
			t.Errorf("rung %d not reached", r)
		}
	}
	var last Record
	f.Observe(&Sample{Series: 1, EventNs: 11e9, ArrivalNs: 11e9, Value: 1000}, func(r *Record) { last = *r })
	if last.Verdict.Rung != RungPass {
		t.Fatalf("rung %v", last.Verdict.Rung)
	}
}

func TestCardinalityCapFailsOpen(t *testing.T) {
	f := NewFilter(DefaultTable(), 2)
	sink, out := collect()
	for id := uint64(1); id <= 3; id++ {
		f.Observe(&Sample{Series: id, EventNs: 0, ArrivalNs: 0, Value: 1}, sink)
	}
	r := (*out)[2]
	if r.Verdict.Flags != FlagUnchecked || r.Verdict.Action != ActionAnnotate || f.Stats().OverCapSamples != 1 || f.Contains(3) {
		t.Fatalf("%+v", r)
	}
}

func TestColdRequiredExpiry(t *testing.T) {
	tab := DefaultTable()
	tab.ColdMode = ColdRequired
	tab.ColdValidUntilNs = 1000
	f := NewFilter(tab, 2)
	sink, out := collect()
	f.Observe(&Sample{Series: 1, EventNs: 0, ArrivalNs: 500, Value: 1}, sink)
	f.Observe(&Sample{Series: 1, EventNs: 1, ArrivalNs: 2000, Value: 1}, sink)
	if (*out)[0].Verdict.Flags != 0 || (*out)[1].Verdict.Flags != FlagUnchecked {
		t.Fatal("cold expiry")
	}
}

func TestNoAllocPerSample(t *testing.T) {
	f := NewFilter(DefaultTable(), 64)
	for id := uint64(1); id <= 32; id++ {
		f.Register(id, counterCfg())
	}
	n := 0
	sink := func(r *Record) { n++ }
	i := int64(0)
	allocs := testing.AllocsPerRun(2000, func() {
		i++
		ts := i * 1_000_000
		f.Observe(&Sample{Series: uint64(i%32) + 1, EventNs: ts, ArrivalNs: ts, Value: float64(i % 7)}, sink)
		if i%50 == 0 {
			f.Tick(ts, sink)
		}
	})
	f.Flush(sink)
	if allocs != 0 {
		t.Fatalf("allocs per run %v", allocs)
	}
}

func TestParseLineRoundsAndSentinels(t *testing.T) {
	l, err := ParseLine(`{"type":"sample","series":"18446744073709551615","event_ns":1,"arrival_ns":2,"seq":"9007199254740993","value":"-Inf"}`)
	if err != nil || l.Sample.Series != math.MaxUint64 || l.Sample.Seq != 9007199254740993 || !math.IsInf(l.Sample.Value, -1) {
		t.Fatalf("%+v %v", l, err)
	}
	l, _ = ParseLine(`{"type":"sample","series":"1","event_ns":1,"arrival_ns":2,"seq":null,"value":0.1}`)
	if l.Sample.HasSeq || l.Sample.Value != 0.1 {
		t.Fatal("null seq")
	}
	if _, err := ParseLine(`{"type":"nope"}`); err == nil {
		t.Fatal("unknown type")
	}
	if _, err := RunStream(strings.NewReader(`{"type":"flush"}`)); err == nil {
		t.Fatal("flush before table")
	}
}
