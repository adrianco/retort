package core

import (
	"bufio"
	"fmt"
	"math"
	"math/rand/v2"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"
)

// Differential random testing (ADR 4, layer 2): random edge-biased streams are run
// through this Go core and through the Rust reference (`plausibility-sim filter`);
// the records must match field by field. The Rust binary is found at
// $PLAUSIBILITY_SIM, else ../../target/release/plausibility-sim. Without it the test
// is skipped, and the golden corpus test still checks the Go core.

func rustBinary(t *testing.T) string {
	t.Helper()
	if p := os.Getenv("PLAUSIBILITY_SIM"); p != "" {
		return p
	}
	p, _ := filepath.Abs("../../target/release/plausibility-sim")
	if _, err := os.Stat(p); err != nil {
		t.Skipf("Rust reference binary not built (%v); run cargo build --release", err)
	}
	return p
}

// genStream writes a random stream in the SPEC.md 7.1 format.
func genStream(rng *rand.Rand) string {
	var b strings.Builder
	line := func(format string, a ...any) { fmt.Fprintf(&b, format+"\n", a...) }

	window := []int64{sec, 100_000_000, 10 * sec}[rng.IntN(3)]
	budget := []uint32{50, 1000, 100_000}[rng.IntN(3)]
	keep := []uint32{0, 1, 3, 10}[rng.IntN(4)]
	maxSeries := []int{3, 8, 64}[rng.IntN(3)]
	line(`{"type":"table","version":1,"window_ns":%d,"global_budget":%d,"sample_keep":%d,"missing_factor":3,"infrequent_factor":2,"cold_mode":"disabled","cold_valid_until_ns":-9223372036854775808,"penalties":[255,128,192,192,96,32,64,64,64,64,32,0],"max_series":%d}`,
		window, budget, keep, maxSeries)

	const nSeries = 6
	counter := make([]bool, nSeries+1)
	for id := 1; id <= nSeries; id++ {
		counter[id] = rng.IntN(2) == 0
		kind := "gauge"
		minV, maxV := "\"-Inf\"", "\"+Inf\""
		if counter[id] {
			kind = "counter"
			minV = "0.0"
		}
		if rng.IntN(3) == 0 {
			maxV = "1000.0"
		}
		step := "\"+Inf\""
		if rng.IntN(3) == 0 {
			step = "50.0"
		}
		interval := []int64{10_000_000, 1 * sec, 10 * sec}[rng.IntN(3)]
		budgetSeries := []uint32{0, 0, 1, 2, 5}[rng.IntN(5)]
		maxLag := []int64{200_000_000, 2 * sec}[rng.IntN(2)]
		line(`{"type":"series","series":"%d","name":"s%d","kind":"%s","expected_interval_ns":%d,"min":%s,"max":%s,"max_step":%s,"max_lag_ns":%d,"max_skew_ns":1000000000,"budget":%d}`,
			id, id, kind, interval, minV, maxV, step, maxLag, budgetSeries)
	}

	arrival := int64(0)
	lastVal := make([]float64, nSeries+1)
	counterVal := make([]float64, nSeries+1)
	var seq uint64
	n := 800 + rng.IntN(1500)
	for i := 0; i < n; i++ {
		switch r := rng.IntN(100); {
		case r < 3:
			arrival += int64(rng.IntN(int(3 * sec)))
			line(`{"type":"tick","now_ns":%d}`, arrival-int64(rng.IntN(int(sec))))
			continue
		case r < 4:
			line(`{"type":"flush"}`)
			continue
		}
		// bursts, quiet spells, and the occasional window-crossing jump
		switch rng.IntN(20) {
		case 0:
			arrival += int64(rng.IntN(int(5 * sec)))
		case 1, 2, 3:
			arrival += int64(rng.IntN(2_000_000))
		default:
			arrival += int64(rng.IntN(int(window / 20)))
		}
		id := 1 + rng.IntN(nSeries+1)
		if id > nSeries {
			id = 1 + rng.IntN(nSeries) // mostly registered; the cap still gets pressure
		}
		event := arrival - int64(rng.IntN(int(3*sec))) + int64(rng.IntN(int(sec)))
		if rng.IntN(30) == 0 {
			event = arrival - int64(rng.IntN(int(4*sec))) // late
		}
		var v float64
		switch rng.IntN(16) {
		case 0:
			v = math.NaN()
		case 1:
			v = math.Inf([]int{1, -1}[rng.IntN(2)])
		case 2:
			v = -1
		case 3:
			v = 1e12
		case 4, 5, 6:
			v = lastVal[id] // repeat: exercises dedup runs
		case 7:
			v = float64(rng.IntN(4))
		default:
			if counter[id] {
				counterVal[id] += float64(rng.IntN(100))
				if rng.IntN(20) == 0 {
					counterVal[id] = float64(rng.IntN(10)) // wrap / reset
				}
				v = counterVal[id]
			} else {
				v = rng.NormFloat64()*100 + 500
			}
		}
		lastVal[id] = v
		seqField := "null"
		if rng.IntN(3) == 0 {
			seq += uint64(rng.IntN(3)) // gaps, duplicates and backwards steps
			if rng.IntN(15) == 0 && seq > 0 {
				seq--
			}
			seqField = fmt.Sprintf(`"%d"`, seq)
		}
		line(`{"type":"sample","series":"%d","event_ns":%d,"arrival_ns":%d,"seq":%s,"value":%s}`,
			id, event, arrival, seqField, FormatF64(v))
	}
	line(`{"type":"flush"}`)
	return b.String()
}

func TestDifferentialAgainstRust(t *testing.T) {
	bin := rustBinary(t)
	dir := t.TempDir()
	rng := rand.New(rand.NewPCG(20261216, 1))
	const streams = 300
	records := 0
	for k := 0; k < streams; k++ {
		text := genStream(rng)
		in := filepath.Join(dir, "in.jsonl")
		out := filepath.Join(dir, "out.jsonl")
		if err := os.WriteFile(in, []byte(text), 0o644); err != nil {
			t.Fatal(err)
		}
		cmd := exec.Command(bin, "filter", in, "--out", out)
		if msg, err := cmd.CombinedOutput(); err != nil {
			t.Fatalf("stream %d: rust filter failed: %v\n%s", k, err, msg)
		}
		fin, err := os.Open(in)
		if err != nil {
			t.Fatal(err)
		}
		lines, err := ReadInput(fin)
		fin.Close()
		if err != nil {
			t.Fatalf("stream %d: %v", k, err)
		}
		got, err := RunStream(lines)
		if err != nil {
			t.Fatalf("stream %d: %v", k, err)
		}
		fout, err := os.Open(out)
		if err != nil {
			t.Fatal(err)
		}
		want, err := ReadRecords(bufio.NewReader(fout))
		fout.Close()
		if err != nil {
			t.Fatalf("stream %d: %v", k, err)
		}
		if err := CompareRecords(want, got); err != nil {
			keep := filepath.Join(os.TempDir(), fmt.Sprintf("plausibility-diff-%d.jsonl", k))
			_ = os.WriteFile(keep, []byte(text), 0o644)
			t.Fatalf("stream %d (saved to %s): %v", k, keep, err)
		}
		records += len(got)
	}
	t.Logf("%d streams, %d records compared identical", streams, records)
}
