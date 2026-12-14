package core

import (
	"math"
	"os"
	"path/filepath"
	"testing"
)

const sec = int64(1_000_000_000)

func testCfg() SeriesConfig {
	return SeriesConfig{ExpectedIntervalNs: sec, Min: 0, Max: 1000, MaxStep: 500, LagLimitNs: 2 * sec, Budget: 5}
}

func run(f *Filter, xs []Sample) []Record {
	var out []Record
	for i := range xs {
		f.Observe(&xs[i], func(r *Record) { out = append(out, *r) })
	}
	return out
}

func TestChecks(t *testing.T) {
	tb := DefaultTable()
	tb.Default = testCfg()
	f := New(16, tb)
	out := run(f, []Sample{
		{Series: 1, EventNs: 0, ArrivalNs: 0, Value: 1},
		{Series: 1, EventNs: sec, ArrivalNs: 4 * sec, Value: 1},              // delayed
		{Series: 1, EventNs: 0, ArrivalNs: 4*sec + 1, Value: 1},              // out of order
		{Series: 1, EventNs: 9 * sec, ArrivalNs: 9 * sec, Value: math.NaN()}, // infrequent + corrupted
	})
	want := []uint16{0, Delayed, OutOfOrder | Delayed, Infrequent | Corrupted}
	for i, w := range want {
		if out[i].Verdict.Flags != w {
			t.Errorf("record %d flags %b want %b", i, out[i].Verdict.Flags, w)
		}
		if out[i].Verdict.Confidence != Confidence(w) {
			t.Errorf("confidence mismatch")
		}
	}
	var miss []Record
	f.Tick(20*sec, func(r *Record) { miss = append(miss, *r) })
	if len(miss) != 1 || miss[0].Kind != KindMissing || miss[0].FirstNs != 12*sec {
		t.Fatalf("missing: %+v", miss)
	}
}

func TestLadderAccounting(t *testing.T) {
	tb := DefaultTable()
	tb.Default = testCfg()
	f := New(4, tb)
	var xs []Sample
	for i := int64(0); i < 100; i++ {
		xs = append(xs, Sample{Series: 1, EventNs: i * 1_000_000, ArrivalNs: i * 1_000_000, Value: 7})
	}
	out := run(f, xs)
	f.Flush(func(r *Record) { out = append(out, *r) })
	var n uint32
	for _, r := range out {
		n += r.Count
	}
	if n != 100 {
		t.Fatalf("count %d", n)
	}
}

func TestVerdictBytes(t *testing.T) {
	v := Verdict{Confidence: 200, Action: ActionSummarise, Flags: Delayed | Summarised, Suppressed: 123456, LagMs: 99, FormatVersion: 1, Rung: RungSummarise, ThresholdVersion: 7}
	b := v.Bytes()
	// identical to the Rust encoding: c8 03 80 08 40e20100 63000000 01 02 0700
	want := [16]byte{200, 3, 0x80, 0x08, 0x40, 0xe2, 0x01, 0x00, 99, 0, 0, 0, 1, 2, 7, 0}
	if b != want {
		t.Fatalf("%x != %x", b, want)
	}
}

func TestNoAllocPerSample(t *testing.T) {
	tb := DefaultTable()
	tb.Default = SeriesConfig{ExpectedIntervalNs: 1_000_000, Budget: 3, Min: math.Inf(-1), Max: math.Inf(1), MaxStep: math.Inf(1)}
	f := New(1000, tb)
	var n uint64
	sink := func(r *Record) { n += uint64(r.Count) }
	i := int64(0)
	allocs := testing.AllocsPerRun(10000, func() {
		x := Sample{Series: uint64(i % 500), EventNs: i * 1000, ArrivalNs: i * 1000, HasSeq: true, Seq: uint64(i), Value: float64(i % 7)}
		f.Observe(&x, sink)
		if i%1000 == 0 {
			f.Tick(i*1000, sink)
		}
		i++
	})
	if allocs != 0 {
		t.Fatalf("allocs per sample = %v", allocs)
	}
}

func corpusDir() string { return filepath.Join("..", "..", "corpus") }

// TestGoldenCorpus runs every corpus/<scenario> through the Go port (ADR 4 layer 1).
func TestGoldenCorpus(t *testing.T) {
	dirs, _ := filepath.Glob(filepath.Join(corpusDir(), "*", "input.jsonl"))
	if len(dirs) == 0 {
		t.Skip("corpus not generated: run `cargo run --release -p plausibility-sim -- corpus`")
	}
	for _, in := range dirs {
		d := filepath.Dir(in)
		t.Run(filepath.Base(d), func(t *testing.T) {
			fi, err := os.Open(in)
			if err != nil {
				t.Fatal(err)
			}
			defer fi.Close()
			ops, err := ReadOps(fi)
			if err != nil {
				t.Fatal(err)
			}
			fe, err := os.Open(filepath.Join(d, "expected.jsonl"))
			if err != nil {
				t.Fatal(err)
			}
			defer fe.Close()
			want, err := ReadRecords(fe)
			if err != nil {
				t.Fatal(err)
			}
			if diff := Diff(RunOps(ops), want); diff != "" {
				t.Fatal(diff)
			}
		})
	}
}

// TestDifferentialRandom runs edge-case random streams (ADR 4 layer 2).
func TestDifferentialRandom(t *testing.T) {
	sp := filepath.Join(corpusDir(), "random", "streams.jsonl")
	fs, err := os.Open(sp)
	if err != nil {
		t.Skip("random streams not generated: run `cargo run --release -p plausibility-sim -- random --out corpus/random`")
	}
	defer fs.Close()
	streams, err := ReadStreams(fs, OpFromMap)
	if err != nil {
		t.Fatal(err)
	}
	fe, err := os.Open(filepath.Join(corpusDir(), "random", "expected.jsonl"))
	if err != nil {
		t.Fatal(err)
	}
	defer fe.Close()
	expected, err := ReadStreams(fe, RecordFromMap)
	if err != nil {
		t.Fatal(err)
	}
	if len(streams) != len(expected) {
		t.Fatalf("stream count mismatch")
	}
	for i := range streams {
		if diff := Diff(RunOps(streams[i]), expected[i]); diff != "" {
			t.Fatalf("stream %d: %s", i, diff)
		}
	}
	t.Logf("%d random streams identical", len(streams))
}

func BenchmarkObserve(b *testing.B) {
	tb := DefaultTable()
	tb.Default = testCfg()
	tb.Default.Budget = 1 << 30
	f := New(100_000, tb)
	sink := func(r *Record) {}
	b.ReportAllocs()
	for i := 0; i < b.N; i++ {
		x := Sample{Series: uint64(i % 100_000), EventNs: int64(i) * 10_000, ArrivalNs: int64(i) * 10_000, Value: float64(i % 100)}
		f.Observe(&x, sink)
	}
}
