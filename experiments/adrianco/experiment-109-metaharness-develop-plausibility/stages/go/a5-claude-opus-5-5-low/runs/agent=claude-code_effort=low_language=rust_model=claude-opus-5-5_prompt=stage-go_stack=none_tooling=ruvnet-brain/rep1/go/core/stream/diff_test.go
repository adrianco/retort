package stream

import (
	"bytes"
	"fmt"
	"math"
	"os"
	"os/exec"
	"path/filepath"
	"strconv"
	"strings"
	"testing"

	"plausibility/core"
)

type rng struct{ s uint64 }

func (r *rng) next() uint64 {
	r.s += 0x9E3779B97F4A7C15
	z := r.s
	z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9
	z = (z ^ (z >> 27)) * 0x94D049BB133111EB
	return z ^ (z >> 31)
}
func (r *rng) n(k uint64) uint64    { return r.next() % k }
func (r *rng) chance(p uint64) bool { return r.n(100) < p }

// GenStream produces a random input stream biased towards edge cases: window
// boundaries, counter wraps, NaN/Inf, sequence gaps and repeats, bursts that cross
// rung thresholds, the cardinality cap, table swaps and backwards ticks (ADR 4).
func GenStream(seed uint64) string {
	r := &rng{seed}
	var b strings.Builder
	tb := core.DefaultTable()
	tb.WindowNs = []int64{1_000_000_000, 100_000_000, 1, 0}[r.n(4)]
	tb.GlobalBudget = uint32([]uint64{100000, 20, 3}[r.n(3)])
	tb.SampleKeep = uint32(r.n(5))
	tb.MissingFactor = int64(r.n(4))
	tb.InfrequentFactor = int64(r.n(4))
	cold := "disabled"
	if r.chance(30) {
		cold = "required"
	}
	validUntil := int64(math.MinInt64)
	if r.chance(50) {
		validUntil = int64(r.n(5_000_000_000))
	}
	pens := make([]string, 12)
	for i := range pens {
		p := core.DefaultPenalties[i]
		if r.chance(20) {
			p = uint8(r.n(256))
		}
		pens[i] = strconv.Itoa(int(p))
	}
	maxSeries := 1 + r.n(6)
	table := func(version uint64) {
		fmt.Fprintf(&b, `{"type":"table","version":%d,"window_ns":%d,"global_budget":%d,"sample_keep":%d,"missing_factor":%d,"infrequent_factor":%d,"cold_mode":"%s","cold_valid_until_ns":%d,"penalties":[%s],"max_series":%d}`+"\n",
			version, tb.WindowNs, tb.GlobalBudget, tb.SampleKeep, tb.MissingFactor, tb.InfrequentFactor, cold, validUntil, strings.Join(pens, ","), maxSeries)
	}
	table(1)
	nser := 1 + r.n(8)
	ids := make([]uint64, nser)
	for i := range ids {
		ids[i] = r.next()
		if r.chance(30) {
			ids[i] = uint64(i)
		}
	}
	fl := func(v float64) string { return F64JSON(v) }
	for i, id := range ids {
		if r.chance(70) {
			kind := "gauge"
			if r.chance(50) {
				kind = "counter"
			}
			iv := []int64{1_000_000_000, 100_000_000, 10_000_000_000, 1}[r.n(4)]
			mn, mx, step := math.Inf(-1), math.Inf(1), math.Inf(1)
			if r.chance(50) {
				mn, mx = 0, 100
			}
			if r.chance(50) {
				step = float64(r.n(50))
			}
			fmt.Fprintf(&b, `{"type":"series","series":"%d","name":"s%d","kind":"%s","expected_interval_ns":%d,"min":%s,"max":%s,"max_step":%s,"max_lag_ns":%d,"max_skew_ns":%d,"budget":%d}`+"\n",
				id, i, kind, iv, fl(mn), fl(mx), fl(step), r.n(3_000_000_000), r.n(2_000_000_000), r.n(6))
		}
	}
	arrival := int64(r.n(3_000_000_000)) - 1_000_000_000
	seqs := make([]uint64, nser)
	last := make([]float64, nser)
	n := 50 + r.n(400)
	for k := uint64(0); k < n; k++ {
		switch {
		case r.chance(8):
			now := arrival + int64(r.n(40_000_000_000)) - 2_000_000_000
			fmt.Fprintf(&b, `{"type":"tick","now_ns":%d}`+"\n", now)
			continue
		case r.chance(1):
			b.WriteString(`{"type":"flush"}` + "\n")
			continue
		case r.chance(1):
			tb.SampleKeep = uint32(r.n(5))
			tb.GlobalBudget = uint32(1 + r.n(50))
			table(2)
			continue
		}
		if r.chance(70) {
			arrival += int64(r.n(30_000_000)) // bursts
		} else if r.chance(90) {
			arrival += int64(r.n(3_000_000_000))
		} else {
			arrival += int64(r.n(60_000_000_000))
		}
		if r.chance(5) { // land exactly on a window boundary
			arrival = (arrival/1_000_000_000 + 1) * 1_000_000_000
		}
		si := int(r.n(nser))
		id := ids[si]
		if r.chance(3) {
			id = r.next() // unknown series: exercises the cap
		}
		event := arrival - int64(r.n(100_000_000))
		if r.chance(10) {
			event = arrival - int64(r.n(10_000_000_000))
		}
		if r.chance(5) {
			event = arrival + int64(r.n(3_000_000_000))
		}
		seq := "null"
		if r.chance(70) {
			seqs[si] += r.n(3)
			if r.chance(5) {
				seqs[si] -= r.n(seqs[si] + 1)
			}
			seq = `"` + strconv.FormatUint(seqs[si], 10) + `"`
			if r.chance(2) {
				seq = `"18446744073709551615"`
			}
		}
		var v float64
		switch r.n(12) {
		case 0:
			v = math.NaN()
		case 1:
			v = math.Inf(1 - 2*int(r.n(2)))
		case 2:
			v = -float64(r.n(10))
		case 3, 4, 5:
			v = last[si] // repeats for dedup runs
		case 6:
			v = 0
			if r.chance(50) {
				v = math.Copysign(0, -1)
			}
		case 7:
			v = math.Float64frombits(r.next())
		default:
			v = last[si] + float64(r.n(40)) - 5 + float64(r.n(1000))/997
		}
		if !math.IsNaN(v) {
			last[si] = v
		}
		fmt.Fprintf(&b, `{"type":"sample","series":"%d","event_ns":%d,"arrival_ns":%d,"seq":%s,"value":%s}`+"\n",
			id, event, arrival, seq, fl(v))
	}
	if r.chance(80) {
		b.WriteString(`{"type":"flush"}` + "\n")
	}
	return b.String()
}

// TestDifferentialAgainstRust runs random edge-case streams through the Go port and
// through the Rust reference (`plausibility-sim filter`) and requires identical output.
// Set PLAUSIBILITY_DIFF_STREAMS to change the number of streams (default 300).
func TestDifferentialAgainstRust(t *testing.T) {
	root := repoRoot(t)
	bin := filepath.Join(root, "target/release/plausibility-sim")
	if _, err := os.Stat(bin); err != nil {
		cmd := exec.Command("cargo", "build", "--release", "-q", "-p", "plausibility-sim")
		cmd.Dir = root
		if out, err := cmd.CombinedOutput(); err != nil {
			t.Skipf("cannot build Rust reference: %v\n%s", err, out)
		}
	}
	nStreams := 300
	if s := os.Getenv("PLAUSIBILITY_DIFF_STREAMS"); s != "" {
		nStreams, _ = strconv.Atoi(s)
	}
	// Batch all streams into one directory and one Rust invocation per stream file.
	dir := t.TempDir()
	total := 0
	for k := 0; k < nStreams; k++ {
		text := GenStream(uint64(k)*7919 + 1)
		in := filepath.Join(dir, fmt.Sprintf("in%d.jsonl", k))
		outp := filepath.Join(dir, fmt.Sprintf("out%d.jsonl", k))
		if err := os.WriteFile(in, []byte(text), 0o644); err != nil {
			t.Fatal(err)
		}
		if out, err := exec.Command(bin, "filter", in, "--out", outp).CombinedOutput(); err != nil {
			t.Fatalf("rust filter on stream %d: %v\n%s", k, err, out)
		}
		rb, err := os.ReadFile(outp)
		if err != nil {
			t.Fatal(err)
		}
		exp, err := ReadRecords(bytes.NewReader(rb))
		if err != nil {
			t.Fatalf("stream %d: %v", k, err)
		}
		lines, err := ReadInput(strings.NewReader(text))
		if err != nil {
			t.Fatal(err)
		}
		act, err := Run(lines)
		if err != nil {
			t.Fatal(err)
		}
		if err := Compare(exp, act); err != nil {
			t.Fatalf("stream %d (seed %d) diverges: %v\ninput kept at %s", k, uint64(k)*7919+1, err, in)
		}
		total += len(act)
	}
	t.Logf("%d streams, %d records identical", nStreams, total)
}
