package core

import (
	"bufio"
	"bytes"
	"fmt"
	"math"
	"math/rand"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"
)

func TestVerdictRoundTripAndReject(t *testing.T) {
	v := Verdict{Confidence: 191, Action: ActionAnnotate, Flags: FlagDelayed | FlagSummarised, Suppressed: 7,
		LagMs: 5000, FormatVersion: 1, Rung: RungSummarise, ThresholdVersion: 3}
	b := v.Bytes()
	if b[0] != 191 || b[1] != 1 || b[12] != 1 || b[13] != 2 {
		t.Fatalf("layout %v", b)
	}
	got, err := VerdictFromBytes(b)
	if err != nil || got != v {
		t.Fatalf("roundtrip %v %v", got, err)
	}
	for _, mut := range []func(*[16]byte){
		func(b *[16]byte) { b[12] = 2 }, func(b *[16]byte) { b[3] |= 0x10 },
		func(b *[16]byte) { b[1] = 5 }, func(b *[16]byte) { b[13] = 4 },
	} {
		c := b
		mut(&c)
		if _, err := VerdictFromBytes(c); err == nil {
			t.Fatal("expected rejection")
		}
	}
}

func TestConfidenceAndFNV(t *testing.T) {
	if Confidence(FlagMissing, &DefaultPenalties) != 0 || Confidence(FlagDelayed, &DefaultPenalties) != 191 ||
		Confidence(0, &DefaultPenalties) != 255 || Confidence(0xFFF, &DefaultPenalties) != 0 {
		t.Fatal("confidence")
	}
	if FNV1a64("") != 0xcbf29ce484222325 || FNV1a64("a") != 0xaf63dc4c8601ec8c {
		t.Fatal("fnv")
	}
}

func collect(f *Filter) (Sink, *[]Record) {
	var out []Record
	return func(r *Record) { out = append(out, *r) }, &out
}

func TestHazards(t *testing.T) {
	tb := DefaultTable()
	f := NewFilter(tb, 8)
	cfg := DefaultSeries()
	cfg.ExpectedIntervalNs = 1e9
	cfg.Min, cfg.Max = 0, 100
	cfg.Budget = 1000
	f.Register(1, cfg)
	sink, out := collect(f)
	obs := func(ev, arr int64, seq uint64, v float64) Record {
		*out = nil
		f.Observe(&Sample{Series: 1, EventNs: ev, ArrivalNs: arr, HasSeq: true, Seq: seq, Value: v}, sink)
		if len(*out) != 1 {
			t.Fatalf("got %d records", len(*out))
		}
		return (*out)[0]
	}
	sec := int64(1e9)
	if r := obs(sec, sec+1e7, 1, 5); r.Verdict.Flags != 0 || r.Verdict.Action != ActionPass || r.Verdict.Confidence != 255 {
		t.Fatalf("clean %+v", r.Verdict)
	}
	if r := obs(2*sec, 2*sec+3e9, 2, 5); r.Verdict.Flags != FlagDelayed || r.Verdict.Confidence != 191 || r.Verdict.LagMs != 3000 {
		t.Fatalf("delayed %+v", r.Verdict)
	}
	if r := obs(3*sec, 3*sec, 3, math.NaN()); r.Verdict.Flags != FlagCorrupted {
		t.Fatalf("nan %+v", r.Verdict)
	}
	if r := obs(4*sec, 4*sec, 4, math.Inf(1)); r.Verdict.Flags != FlagOverflow {
		t.Fatalf("inf %+v", r.Verdict)
	}
	if r := obs(5*sec, 5*sec, 5, 500); r.Verdict.Flags != FlagCorrupted {
		t.Fatalf("bounds %+v", r.Verdict)
	}
	if r := obs(4*sec, 5*sec, 6, 5); r.Verdict.Flags&FlagOutOfOrder == 0 {
		t.Fatalf("ooo %+v", r.Verdict)
	}
	if r := obs(9*sec, 9*sec, 7, 5); r.Verdict.Flags != FlagInfrequent {
		t.Fatalf("infrequent %+v", r.Verdict)
	}
	// missing fires once, in order
	*out = nil
	f.Tick(20*sec, sink)
	f.Tick(30*sec, sink)
	if len(*out) != 1 || (*out)[0].Kind != KindMissing || (*out)[0].Verdict.Confidence != 0 {
		t.Fatalf("missing %+v", *out)
	}
}

func TestLadderAndOverCap(t *testing.T) {
	f := NewFilter(DefaultTable(), 1)
	cfg := DefaultSeries()
	cfg.Budget = 4
	f.Register(1, cfg)
	sink, out := collect(f)
	for i := 0; i < 400; i++ {
		f.Observe(&Sample{Series: 1, EventNs: int64(i), ArrivalNs: int64(i) * 1000, Value: float64(i % 3)}, sink)
	}
	if r, _ := f.RungOf(1); r != RungSample {
		t.Fatalf("rung %v", r)
	}
	f.Flush(sink)
	var weight uint32
	for _, r := range *out {
		weight += 1 + r.Verdict.Suppressed
	}
	if weight != 400 {
		t.Fatalf("records account for %d samples, want 400", weight)
	}
	*out = nil
	f.Observe(&Sample{Series: 2, Value: 1}, sink)
	r := (*out)[0]
	if r.Verdict.Flags != FlagUnchecked || r.Verdict.Action != ActionAnnotate || f.Stats().OverCapSamples != 1 || f.Contains(2) {
		t.Fatalf("overcap %+v", r.Verdict)
	}
}

func TestNoAllocPerSample(t *testing.T) {
	f := NewFilter(DefaultTable(), 16)
	sink := Sink(func(*Record) {})
	s := Sample{Series: 1, Value: 1}
	f.Observe(&s, sink)
	a := testing.AllocsPerRun(1000, func() {
		s.EventNs += 1e9
		s.ArrivalNs += 1e9
		f.Observe(&s, sink)
	})
	if a != 0 {
		t.Fatalf("allocs per sample: %v", a)
	}
}

// TestDifferentialAgainstRust feeds random streams to the Rust reference binary (if built)
// and requires identical records.
func TestDifferentialAgainstRust(t *testing.T) {
	bin, _ := filepath.Abs("../../target/release/plausibility-sim")
	if _, err := os.Stat(bin); err != nil {
		t.Skip("rust reference binary not built (cargo build --release)")
	}
	vals := []float64{0, 1, 1, 2, -1, 1e12, math.NaN(), math.Inf(1), math.Inf(-1), 3.5, 100, -0.0}
	for seed := int64(0); seed < 20; seed++ {
		rng := rand.New(rand.NewSource(seed))
		var b strings.Builder
		fmt.Fprintf(&b, `{"type":"table","version":2,"window_ns":1000000000,"global_budget":%d,"sample_keep":%d,"missing_factor":3,"infrequent_factor":2,"cold_mode":"%s","cold_valid_until_ns":%d,"penalties":[255,128,192,192,96,32,64,64,64,64,32,0],"max_series":5}`+"\n",
			20+rng.Intn(300), rng.Intn(5), []string{"disabled", "required"}[rng.Intn(2)], rng.Int63n(60e9))
		for i := 0; i < 4; i++ {
			kind := []string{"gauge", "counter"}[rng.Intn(2)]
			fmt.Fprintf(&b, `{"type":"series","series":"%d","name":"s%d","kind":"%s","expected_interval_ns":%d,"min":0.0,"max":"+Inf","max_step":%s,"max_lag_ns":2000000000,"max_skew_ns":1000000000,"budget":%d}`+"\n",
				i, i, kind, int64(1e8)*(1+int64(rng.Intn(20))), []string{`"+Inf"`, "2.5"}[rng.Intn(2)], rng.Intn(8))
		}
		now := int64(1e9)
		seq := map[int]uint64{}
		for i := 0; i < 3000; i++ {
			now += int64(rng.Intn(40e6))
			id := rng.Intn(6) // 4,5 exceed the cap sometimes
			ev := now - int64(rng.Intn(3e9)) + int64(rng.Intn(1e9))
			seq[id] += uint64(rng.Intn(3))
			sq := "null"
			if rng.Intn(3) > 0 {
				sq = fmt.Sprintf(`"%d"`, seq[id])
			}
			var v string
			if rng.Intn(4) == 0 {
				v = FormatF64(vals[rng.Intn(len(vals))])
			} else {
				v = FormatF64(float64(rng.Intn(50)) / 4)
			}
			fmt.Fprintf(&b, `{"type":"sample","series":"%d","event_ns":%d,"arrival_ns":%d,"seq":%s,"value":%s}`+"\n", id, ev, now, sq, v)
			if rng.Intn(10) == 0 {
				fmt.Fprintf(&b, `{"type":"tick","now_ns":%d}`+"\n", now+int64(rng.Intn(2e9))-5e8)
			}
		}
		b.WriteString(`{"type":"flush"}` + "\n")
		dir := t.TempDir()
		in := filepath.Join(dir, "in.jsonl")
		os.WriteFile(in, []byte(b.String()), 0o644)
		rustOut, err := exec.Command(bin, "filter", in).Output()
		if err != nil {
			t.Fatal(err)
		}
		got, err := RunStream(strings.NewReader(b.String()))
		if err != nil {
			t.Fatal(err)
		}
		sc := bufio.NewScanner(bytes.NewReader(rustOut))
		sc.Buffer(make([]byte, 1<<20), 1<<26)
		n := 0
		for sc.Scan() {
			want, err := ParseRecord(sc.Bytes())
			if err != nil {
				t.Fatal(err)
			}
			if n >= len(got) || RecordDiff(&want, &got[n]) != "" {
				t.Fatalf("seed %d record %d differs\nwant %s", seed, n, RecordJSON(&want))
			}
			n++
		}
		if n != len(got) || n == 0 {
			t.Fatalf("seed %d: rust %d records, go %d", seed, n, len(got))
		}
	}
}
