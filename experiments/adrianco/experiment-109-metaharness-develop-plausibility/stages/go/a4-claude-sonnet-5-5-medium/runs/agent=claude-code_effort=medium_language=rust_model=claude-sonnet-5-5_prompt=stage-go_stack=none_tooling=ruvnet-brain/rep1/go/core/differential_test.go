package core

import (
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

// Differential test (ADR 4, layer 2): edge-biased random streams are run through the
// Rust reference (`plausibility-sim filter`) and the Go port and must match exactly.
// Skipped when the Rust binary has not been built (`cargo build --release`).

func fj(v float64) string {
	switch {
	case math.IsNaN(v):
		return `"NaN"`
	case math.IsInf(v, 1):
		return `"+Inf"`
	case math.IsInf(v, -1):
		return `"-Inf"`
	}
	return fmt.Sprintf("%v", v)
}

func genStream(seed int64) string {
	r := rand.New(rand.NewSource(seed))
	var b strings.Builder
	maxSeries := 2 + r.Intn(5) // small cap so the cardinality limit is exercised
	fmt.Fprintf(&b, `{"type":"table","version":%d,"window_ns":%d,"global_budget":%d,"sample_keep":%d,"missing_factor":3,"infrequent_factor":2,"cold_mode":"%s","cold_valid_until_ns":%d,"penalties":[255,128,192,192,96,32,64,64,64,64,32,0],"max_series":%d}`+"\n",
		1+r.Intn(3), 1_000_000_000, []int{50, 100000}[r.Intn(2)], r.Intn(4), []string{"disabled", "required"}[r.Intn(2)],
		int64(r.Intn(20))*1_000_000_000, maxSeries)
	nser := 1 + r.Intn(maxSeries+1)
	for s := 1; s <= nser; s++ {
		if r.Intn(3) == 0 {
			continue // unregistered: default config
		}
		kind := []string{"gauge", "counter"}[r.Intn(2)]
		fmt.Fprintf(&b, `{"type":"series","series":"%d","name":"s%d","kind":"%s","expected_interval_ns":%d,"min":%s,"max":%s,"max_step":%s,"max_lag_ns":%d,"max_skew_ns":%d,"budget":%d}`+"\n",
			s, s, kind, []int64{100_000_000, 1_000_000_000, 5_000_000_000}[r.Intn(3)],
			fj([]float64{math.Inf(-1), 0, -10}[r.Intn(3)]), fj([]float64{math.Inf(1), 1000, 50}[r.Intn(3)]),
			fj([]float64{math.Inf(1), 5, 100}[r.Intn(3)]), []int64{500_000_000, 2_000_000_000}[r.Intn(2)],
			[]int64{0, 1_000_000_000}[r.Intn(2)], []int{0, 3, 20}[r.Intn(3)])
	}
	arr := int64(r.Intn(3)) * 999_999_999
	seq := uint64(r.Intn(5))
	val := 10.0
	for i := 0; i < 600; i++ {
		switch r.Intn(4) {
		case 0:
			arr += int64(r.Intn(3_000_000)) // burst
		case 1:
			arr += 999_999_000 + int64(r.Intn(2_000)) // window boundary
		default:
			arr += int64(r.Intn(400_000_000))
		}
		ev := arr - int64(r.Intn(3_000_000_000)) + int64(r.Intn(1_500_000_000))
		switch r.Intn(12) {
		case 0:
			val = math.NaN()
		case 1:
			val = math.Inf(1 - 2*r.Intn(2))
		case 2:
			val = -val
		case 3:
			val = 0
		case 4:
			val = math.Copysign(0, -1)
		case 5:
			val = val / 2
		default:
			val += float64(r.Intn(7)) - 2
		}
		seq += uint64(r.Intn(3))
		seqS := fmt.Sprintf(`"%d"`, seq)
		if r.Intn(3) == 0 {
			seqS = "null"
		}
		fmt.Fprintf(&b, `{"type":"sample","series":"%d","event_ns":%d,"arrival_ns":%d,"seq":%s,"value":%s}`+"\n",
			1+r.Intn(nser+1), ev, arr, seqS, fj(val))
		if r.Intn(6) == 0 {
			fmt.Fprintf(&b, `{"type":"tick","now_ns":%d}`+"\n", arr+int64(r.Intn(8_000_000_000)))
		}
	}
	b.WriteString(`{"type":"tick","now_ns":` + fmt.Sprint(arr+20_000_000_000) + "}\n{\"type\":\"flush\"}\n")
	return b.String()
}

func rustBinary() string {
	for _, p := range []string{"../../target/release/plausibility-sim", "../../target/debug/plausibility-sim"} {
		if abs, err := filepath.Abs(p); err == nil {
			if _, err := os.Stat(abs); err == nil {
				return abs
			}
		}
	}
	return ""
}

func TestDifferentialAgainstRust(t *testing.T) {
	bin := rustBinary()
	if bin == "" {
		t.Skip("Rust reference binary not built (cargo build --release)")
	}
	dir := t.TempDir()
	n := 200
	if testing.Short() {
		n = 20
	}
	for seed := int64(1); seed <= int64(n); seed++ {
		text := genStream(seed)
		in := filepath.Join(dir, "in.jsonl")
		if err := os.WriteFile(in, []byte(text), 0o644); err != nil {
			t.Fatal(err)
		}
		var stdout, stderr bytes.Buffer
		cmd := exec.Command(bin, "filter", in)
		cmd.Stdout, cmd.Stderr = &stdout, &stderr
		if err := cmd.Run(); err != nil {
			t.Fatalf("seed %d: rust failed: %v\n%s", seed, err, stderr.String())
		}
		want, err := ParseRecords(&stdout)
		if err != nil {
			t.Fatalf("seed %d: %v", seed, err)
		}
		got, err := RunStream(strings.NewReader(text))
		if err != nil {
			t.Fatalf("seed %d: %v", seed, err)
		}
		if err := CompareRecords(want, got); err != nil {
			t.Fatalf("seed %d: %v", seed, err)
		}
	}
}
