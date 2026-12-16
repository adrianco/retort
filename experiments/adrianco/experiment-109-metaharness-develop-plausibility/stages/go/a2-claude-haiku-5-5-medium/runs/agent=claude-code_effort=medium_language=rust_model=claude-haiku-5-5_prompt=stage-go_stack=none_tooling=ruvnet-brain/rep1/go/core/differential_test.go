package plausibility_test

import (
	"fmt"
	"math"
	"math/rand/v2"
	"os"
	"os/exec"
	"path/filepath"
	"strconv"
	"strings"
	"testing"

	plausibility "plausibility/core"
	"plausibility/core/internal/stream"
)

// The differential test (ADR 4, layer 2) generates random edge-biased streams, runs
// them through the Rust reference (`plausibility-sim filter`) and the Go port, and
// requires identical records. It needs the Rust binary:
//
//	cargo build --release -p plausibility-sim
//
// and skips otherwise. PLAUSIBILITY_SIM overrides the binary path; PLAUSIBILITY_STREAMS
// sets the number of generated streams (default 150, or 20 with -short).

const (
	genNs      = int64(1_000_000_000)
	genMs      = int64(1_000_000)
	genStreams = 150
)

// jsonFloat writes a float as SPEC.md 7 does: a JSON number, or a quoted special value.
func jsonFloat(v float64) string {
	switch {
	case math.IsNaN(v):
		return `"NaN"`
	case math.IsInf(v, 1):
		return `"+Inf"`
	case math.IsInf(v, -1):
		return `"-Inf"`
	}
	return strconv.FormatFloat(v, 'g', -1, 64)
}

type genStream struct {
	rng    *rand.Rand
	lines  []string
	series []uint64
	cfgs   map[uint64]plausibility.SeriesConfig
	last   map[uint64]float64
	seqOf  map[uint64]uint64
	ctr    map[uint64]float64
}

func pick[T any](r *rand.Rand, xs ...T) T { return xs[r.IntN(len(xs))] }

// genStreamText returns the JSON Lines input for one random stream.
func genStreamText(seed uint64) string {
	g := &genStream{
		rng:   rand.New(rand.NewPCG(seed, seed^0x9e3779b97f4a7c15)),
		cfgs:  map[uint64]plausibility.SeriesConfig{},
		last:  map[uint64]float64{},
		seqOf: map[uint64]uint64{},
		ctr:   map[uint64]float64{},
	}
	r := g.rng

	maxSeries := pick(r, 2, 3, 4, 8, 64)
	nSeries := 1 + r.IntN(6)
	windowNs := pick(r, 100*genMs, 500*genMs, genNs)
	tbl := fmt.Sprintf(
		`{"type":"table","version":%d,"window_ns":%d,"global_budget":%d,"sample_keep":%d,"missing_factor":%d,"infrequent_factor":%d,"cold_mode":"%s","cold_valid_until_ns":%d,"penalties":[255,128,192,192,96,32,64,64,64,64,32,0],"max_series":%d}`,
		pick(r, 1, 2, 7),
		windowNs,
		pick(r, 5, 40, 100000),
		pick(r, 0, 1, 3, 10),
		pick(r, 1, 3),
		pick(r, 1, 2),
		pick(r, "disabled", "required"),
		pick(r, int64(math.MinInt64), int64(0), 3*genNs),
		maxSeries,
	)
	g.lines = append(g.lines, tbl)

	for i := 0; i < nSeries; i++ {
		name := fmt.Sprintf("s%d", i)
		id := plausibility.SeriesID(name)
		g.series = append(g.series, id)
		cfg := plausibility.DefaultSeriesConfig()
		if r.IntN(3) == 0 {
			cfg.Kind = plausibility.KindCounter
			cfg.Max = math.Inf(1)
			cfg.MaxStep = math.Inf(1)
		} else {
			cfg.Min = pick(r, 0.0, math.Inf(-1))
			cfg.Max = pick(r, 1000.0, math.Inf(1))
			cfg.MaxStep = pick(r, 100.0, math.Inf(1))
		}
		cfg.ExpectedIntervalNs = pick(r, 100*genMs, genNs, 5*genNs)
		cfg.MaxLagNs = pick(r, 2*genNs, 200*genMs)
		cfg.MaxSkewNs = pick(r, genNs, 100*genMs)
		cfg.Budget = pick(r, uint32(0), 3, 50)
		g.cfgs[id] = cfg
		// Register most series explicitly; the rest take the default config on first sample.
		if r.IntN(4) != 0 {
			g.lines = append(g.lines, fmt.Sprintf(
				`{"type":"series","series":"%d","name":"%s","kind":"%s","expected_interval_ns":%d,"min":%s,"max":%s,"max_step":%s,"max_lag_ns":%d,"max_skew_ns":%d,"budget":%d}`,
				id, name, kindName(cfg.Kind), cfg.ExpectedIntervalNs, jsonFloat(cfg.Min), jsonFloat(cfg.Max),
				jsonFloat(cfg.MaxStep), cfg.MaxLagNs, cfg.MaxSkewNs, cfg.Budget))
		}
	}

	t := int64(0)
	steps := 300 + r.IntN(900)
	for k := 0; k < steps; k++ {
		switch x := r.IntN(100); {
		case x < 4:
			// tick somewhere near the current time, possibly earlier than before
			now := t + int64(r.IntN(3*int(genNs))) - genNs
			g.lines = append(g.lines, fmt.Sprintf(`{"type":"tick","now_ns":%d}`, now))
		case x < 5:
			g.lines = append(g.lines, `{"type":"flush"}`)
		case x < 8:
			// a dense burst on one series: enough samples in one window to climb the
			// whole spike ladder (rung sample needs more than 16 x budget)
			id := g.series[r.IntN(len(g.series))]
			for b := 20 + r.IntN(200); b > 0; b-- {
				t += int64(r.IntN(int(genMs)))
				g.sample(id, t)
			}
		default:
			// advance event time; bursts use tiny steps, sometimes zero
			switch r.IntN(5) {
			case 0:
				t += int64(r.IntN(3)) * genMs
			case 1:
				t += int64(r.IntN(int(2 * genNs)))
			default:
				t += 100 * genMs * int64(1+r.IntN(12))
			}
			id := g.series[r.IntN(len(g.series))]
			g.sample(id, t)
		}
	}
	if r.IntN(2) == 0 {
		g.lines = append(g.lines, `{"type":"flush"}`)
	}
	return strings.Join(g.lines, "\n") + "\n"
}

func kindName(k plausibility.Kind) string {
	if k == plausibility.KindCounter {
		return "counter"
	}
	return "gauge"
}

func (g *genStream) sample(id uint64, event int64) {
	r := g.rng
	cfg := g.cfgs[id]
	// lag: mostly small, sometimes large (DELAYED), sometimes negative (CORRUPTED skew)
	var lag int64
	switch r.IntN(10) {
	case 0:
		lag = int64(r.IntN(int(5*genNs))) - int64(genNs)
	case 1:
		lag = 3 * genNs
	default:
		lag = int64(r.IntN(int(40 * genMs)))
	}
	arrival := event + lag

	var v float64
	last := g.last[id]
	c := g.ctr[id]
	switch r.IntN(20) {
	case 0:
		v = math.NaN()
	case 1:
		v = pick(r, math.Inf(1), math.Inf(-1))
	case 2:
		v = -float64(r.IntN(10))
	case 3:
		v = pick(r, 1e12, 1000*last+1, 0.0, math.Copysign(0, -1))
	case 4, 5:
		v = last // repeats feed dedup
	case 6:
		c = 0 // counter reset
		v = c
	default:
		if cfg.Kind == plausibility.KindCounter {
			c += float64(r.IntN(50))
			v = c
		} else {
			v = float64(r.IntN(1000)) + float64(r.IntN(8))/8
		}
	}
	g.ctr[id] = c
	g.last[id] = v

	seq := ""
	if r.IntN(2) == 0 {
		s := g.seqOf[id]
		switch r.IntN(10) {
		case 0: // repeated sequence number
		case 1:
			if s > 0 {
				s-- // out of order by sequence
			}
		default:
			s += uint64(1 + r.IntN(3))
		}
		g.seqOf[id] = s
		seq = fmt.Sprintf(`"%d"`, s)
	} else {
		seq = "null"
	}
	g.lines = append(g.lines, fmt.Sprintf(
		`{"type":"sample","series":"%d","event_ns":%d,"arrival_ns":%d,"seq":%s,"value":%s}`,
		id, event, arrival, seq, jsonFloat(v)))
}

// runRustFilter runs the Rust reference hot path on one input stream.
func runRustFilter(t *testing.T, bin, dir, input string) []plausibility.Record {
	t.Helper()
	in := filepath.Join(dir, "input.jsonl")
	out := filepath.Join(dir, "expected.jsonl")
	if err := os.WriteFile(in, []byte(input), 0o644); err != nil {
		t.Fatal(err)
	}
	cmd := exec.Command(bin, "filter", in, "--out", out)
	if msg, err := cmd.CombinedOutput(); err != nil {
		t.Fatalf("rust filter failed: %v\n%s", err, msg)
	}
	f, err := os.Open(out)
	if err != nil {
		t.Fatal(err)
	}
	defer f.Close()
	recs, err := stream.ParseRecords(f)
	if err != nil {
		t.Fatal(err)
	}
	return recs
}

func TestDifferentialAgainstRustReference(t *testing.T) {
	bin := os.Getenv("PLAUSIBILITY_SIM")
	if bin == "" {
		bin = filepath.Join(repoRoot, "target", "release", "plausibility-sim")
	}
	if _, err := os.Stat(bin); err != nil {
		t.Skipf("Rust reference binary not found (%v); build with `cargo build --release -p plausibility-sim`", err)
	}
	n := genStreams
	if testing.Short() {
		n = 20
	}
	if v, err := strconv.Atoi(os.Getenv("PLAUSIBILITY_STREAMS")); err == nil && v > 0 {
		n = v
	}

	var records int
	var seenFlags uint16
	var seenRungs [4]bool
	var seenKinds [4]bool
	var overCap bool
	for seed := uint64(1); seed <= uint64(n); seed++ {
		input := genStreamText(seed)
		inputs, err := stream.ReadInput(strings.NewReader(input))
		if err != nil {
			t.Fatalf("seed %d: generated input does not parse: %v", seed, err)
		}
		goRecs, err := stream.Run(inputs)
		if err != nil {
			t.Fatalf("seed %d: %v", seed, err)
		}
		rustRecs := runRustFilter(t, bin, t.TempDir(), input)
		if err := stream.CompareRecords(rustRecs, goRecs); err != nil {
			// keep the failing stream for reproduction
			keep := filepath.Join(os.TempDir(), fmt.Sprintf("plausibility-diff-seed-%d.jsonl", seed))
			_ = os.WriteFile(keep, []byte(input), 0o644)
			t.Fatalf("seed %d (stream kept at %s): %v", seed, keep, err)
		}
		records += len(goRecs)
		for _, r := range goRecs {
			seenFlags |= r.Verdict.Flags
			seenRungs[r.Verdict.Rung] = true
			seenKinds[r.Kind] = true
			overCap = overCap || r.Verdict.Flags&plausibility.FlagUnchecked != 0
		}
	}
	t.Logf("%d streams, %d records compared, identical", n, records)

	// The comparison is only meaningful if the generator reaches the hard cases.
	if n >= 100 {
		// Hot-path hazards (SPEC.md section 1: the hot path never sets bits 1, 8, 9).
		hot := []int{0, 2, 3, 4, 5, 6, 7}
		for _, bit := range hot {
			if seenFlags&(1<<bit) == 0 {
				t.Errorf("generator never produced hot hazard bit %d (%s)", bit, plausibility.FlagNames[bit])
			}
		}
		if cold := plausibility.FlagZeroed | plausibility.FlagCoordination | plausibility.FlagDegradation; seenFlags&cold != 0 {
			t.Errorf("hot path set a cold-path flag: %#x", seenFlags&cold)
		}
		for r, ok := range seenRungs {
			if !ok {
				t.Errorf("generator never reached rung %d", r)
			}
		}
		for k, ok := range seenKinds {
			if !ok {
				t.Errorf("generator never produced record kind %d", k)
			}
		}
		if !overCap {
			t.Errorf("generator never hit the cardinality cap")
		}
	}
}
