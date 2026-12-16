package core

import (
	"bytes"
	"fmt"
	"math"
	"os"
	"os/exec"
	"path/filepath"
	"strconv"
	"testing"
)

// Differential random testing against the Rust reference (ADR 4 layer 2).
//
// A generator biased towards edge cases (window boundaries, counter wraps, NaN/Inf/-0,
// sequence gaps and duplicates, bursts across every rung, cardinality at the cap,
// cold-path expiry, table swaps, backwards ticks, saturating time arithmetic) writes
// streams; `plausibility-sim filter-many` runs them all through the Rust core in one
// process; the Go core runs the same streams; records must be identical field by field.
// PLAUSIBILITY_DIFF_STREAMS sets the number of streams (default 2000).

type gen struct{ r rng }

func (g *gen) pick(n int) int           { return int(g.r.below(uint64(n))) }
func (g *gen) chance(num, den int) bool { return g.pick(den) < num }
func (g *gen) i64s(xs ...int64) int64   { return xs[g.pick(len(xs))] }

func (g *gen) value(last float64) float64 {
	switch g.pick(20) {
	case 0:
		return math.NaN()
	case 1:
		return math.Inf(1 - 2*g.pick(2))
	case 2:
		return math.Copysign(0, -1)
	case 3:
		return -last
	case 4:
		return math.Float64frombits(g.r.next() &^ (0x7FF << 52) >> uint(g.pick(2))) // subnormal/small
	case 5:
		v := math.Float64frombits(g.r.next())
		if math.IsNaN(v) || math.IsInf(v, 0) {
			return 1e300
		}
		return v
	case 6:
		return 1e12
	case 7, 8, 9, 10, 11:
		return last // repeats feed dedup runs
	case 12:
		return 0
	default:
		return last + float64(g.pick(200)) - 50 + float64(g.pick(1000))/1000
	}
}

func (g *gen) config() SeriesConfig {
	c := DefaultGauge()
	if g.chance(1, 2) {
		c.Kind = KindCounter
	}
	c.ExpectedIntervalNs = g.i64s(MS, 10*MS, 100*MS, S, 10*S, 0, -S, 1)
	switch g.pick(4) {
	case 0:
		c.Min, c.Max = 0, 1000
	case 1:
		c.Min, c.Max = -100, 100
	case 2:
		c.Min, c.Max = math.NaN(), math.Inf(1)
	}
	c.MaxStep = []float64{math.Inf(1), 10, 100, 0, math.NaN()}[g.pick(5)]
	c.MaxLagNs = g.i64s(2*S, 0, 50*MS, math.MaxInt64, -1)
	c.MaxSkewNs = g.i64s(S, 0, math.MaxInt64, math.MinInt64, 10*MS)
	c.Budget = uint32(g.i64s(0, 0, 0, 1, 2, 4, 50, math.MaxUint32))
	return c
}

func (g *gen) table() ThresholdTable {
	t := DefaultTable()
	t.Version = uint16(g.r.next())
	t.WindowNs = g.i64s(S, S, 100*MS, 7*S, 1, 0, -S, 999_999_999)
	t.GlobalBudget = uint32(g.i64s(100_000, 5, 20, 100, 0, math.MaxUint32))
	t.SampleKeep = uint32(g.i64s(10, 0, 1, 2, 3, 7))
	t.MissingFactor = g.i64s(3, 0, 1, 2, math.MaxInt64/2, -1)
	t.InfrequentFactor = g.i64s(2, 1, 3, 0, math.MaxInt64)
	if g.chance(1, 4) {
		t.ColdMode = ColdRequired
		t.ColdValidUntilNs = g.i64s(math.MinInt64, math.MaxInt64, 0, 5*S, 20*S)
	}
	if g.chance(1, 4) {
		for i := range t.Penalties {
			t.Penalties[i] = uint8(g.r.next())
		}
	}
	return t
}

func (g *gen) stream() []InputLine {
	var ls []InputLine
	tb := g.table()
	maxSeries := uint64(g.i64s(0, 1, 2, 3, 8, 64))
	ls = append(ls, InputLine{Type: LineTable, Table: tb, MaxSeries: maxSeries})
	nseries := 1 + g.pick(10)
	ids := make([]uint64, nseries)
	for i := range ids {
		ids[i] = g.r.next() >> uint(g.pick(64))
	}
	for _, id := range ids {
		if g.chance(2, 3) {
			ls = append(ls, InputLine{Type: LineSeries, ID: id, Name: "s" + strconv.FormatUint(id, 10), Config: g.config()})
		}
	}
	base := g.i64s(0, 0, 0, 1_700_000_000*S, -50*S, math.MaxInt64-1000*S, math.MinInt64+10*S)
	now := base
	last := make([]float64, nseries)
	seq := make([]uint64, nseries)
	for i := range seq {
		seq[i] = g.r.next() >> uint(g.pick(64))
	}
	n := 20 + g.pick(1500)
	burst := 0
	for k := 0; k < n; k++ {
		// time step
		switch {
		case burst > 0:
			burst--
			now = satAdd(now, int64(g.pick(5_000_000)))
		case g.chance(1, 60):
			burst = 20 + g.pick(300)
		default:
			switch g.pick(12) {
			case 0:
				// land exactly on a window boundary
				w := tb.WindowNs
				if w <= 0 {
					w = 1
				}
				now = satMul(floorDiv(now, w)+1, w)
			case 1:
				now = satAdd(now, int64(g.r.below(uint64(200*S)))) // beyond a wheel rotation
			case 2:
				now = satSub(now, int64(g.pick(int(2*S)))) // arrival goes backwards
			case 3:
				// same arrival time
			default:
				now = satAdd(now, int64(g.r.below(uint64(1500*MS))))
			}
		}
		switch op := g.pick(100); {
		case op < 8:
			t := now
			if g.chance(1, 5) {
				t = satSub(now, int64(g.r.below(uint64(5*S))))
			}
			ls = append(ls, InputLine{Type: LineTick, NowNs: t})
		case op < 9:
			ls = append(ls, InputLine{Type: LineFlush})
		case op < 10:
			i := g.pick(nseries)
			ls = append(ls, InputLine{Type: LineSeries, ID: ids[i], Name: "r", Config: g.config()})
		case op < 11:
			tb = g.table()
			ls = append(ls, InputLine{Type: LineTable, Table: tb, MaxSeries: maxSeries})
		default:
			i := g.pick(nseries)
			if g.chance(1, 3) {
				i = 0 // a hot series
			}
			if g.chance(1, 50) {
				i = g.pick(nseries) // spread
			}
			lag := int64(20 * MS)
			switch g.pick(10) {
			case 0:
				lag = -int64(g.r.below(uint64(3 * S)))
			case 1:
				lag = int64(g.r.below(uint64(10 * S)))
			case 2:
				lag = g.i64s(math.MaxInt64, math.MinInt64, 0)
			}
			s := Sample{Series: ids[i], ArrivalNs: now, EventNs: satSub(now, lag)}
			switch g.pick(6) {
			case 0, 1:
				s.HasSeq = true
				seq[i]++
				s.Seq = seq[i]
			case 2:
				s.HasSeq = true
				s.Seq = seq[i] - uint64(g.pick(3)) // duplicate or behind
			case 3:
				s.HasSeq = true
				seq[i] += uint64(g.pick(1000)) // gap (wraps at u64 max)
				s.Seq = seq[i]
			}
			v := g.value(last[i])
			if g.chance(1, 30) {
				v = float64(g.pick(5)) // counter wrap / reset
			}
			last[i] = v
			if math.IsNaN(v) || math.IsInf(v, 0) {
				last[i] = 1
			}
			s.Value = v
			ls = append(ls, InputLine{Type: LineSample, Sample: s})
		}
	}
	if g.chance(9, 10) {
		ls = append(ls, InputLine{Type: LineTick, NowNs: satAdd(now, 3600*S)}, InputLine{Type: LineFlush})
	}
	return ls
}

func rustSim(t *testing.T, root string) string {
	if _, err := exec.LookPath("cargo"); err != nil {
		t.Skip("cargo not found: differential test against the Rust reference skipped")
	}
	cmd := exec.Command("cargo", "build", "--quiet", "--release", "-p", "plausibility-sim")
	cmd.Dir = root
	if out, err := cmd.CombinedOutput(); err != nil {
		t.Fatalf("cargo build: %v\n%s", err, out)
	}
	return filepath.Join(root, "target", "release", "plausibility-sim")
}

func TestDifferentialAgainstRust(t *testing.T) {
	if testing.Short() {
		t.Skip("short mode")
	}
	root := repoRoot(t)
	bin := rustSim(t, root)
	n := 2000
	if s := os.Getenv("PLAUSIBILITY_DIFF_STREAMS"); s != "" {
		n, _ = strconv.Atoi(s)
	}
	seed0 := uint64(0xD1FF)
	if s := os.Getenv("PLAUSIBILITY_DIFF_SEED"); s != "" {
		seed0, _ = strconv.ParseUint(s, 10, 64)
	}
	dir := t.TempDir()
	in, out := filepath.Join(dir, "in"), filepath.Join(dir, "out")
	if err := os.MkdirAll(in, 0o755); err != nil {
		t.Fatal(err)
	}
	streams := make([][]InputLine, n)
	totalLines := 0
	for k := 0; k < n; k++ {
		g := gen{r: rng(seed0 + uint64(k))}
		streams[k] = g.stream()
		var b bytes.Buffer
		for i := range streams[k] {
			b.WriteString(InputLineJSON(&streams[k][i]))
			b.WriteByte('\n')
		}
		totalLines += len(streams[k])
		if err := os.WriteFile(filepath.Join(in, fmt.Sprintf("%06d.jsonl", k)), b.Bytes(), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	cmd := exec.Command(bin, "filter-many", in, out)
	if o, err := cmd.CombinedOutput(); err != nil {
		t.Fatalf("rust filter-many: %v\n%s", err, o)
	}
	totalRecords := 0
	for k := 0; k < n; k++ {
		name := fmt.Sprintf("%06d.jsonl", k)
		// Go reads the stream back from the file, exactly as Rust did.
		text, _ := os.ReadFile(filepath.Join(in, name))
		lines, err := ParseInput(bytes.NewReader(text))
		if err != nil {
			t.Fatalf("stream %d: %v", k, err)
		}
		goRecs, _ := RunStream(lines)
		rb, err := os.ReadFile(filepath.Join(out, name))
		if err != nil {
			t.Fatal(err)
		}
		rustRecs, err := ParseRecords(bytes.NewReader(rb))
		if err != nil {
			t.Fatalf("stream %d: parsing Rust output: %v", k, err)
		}
		if err := CompareRecords(rustRecs, goRecs); err != nil {
			t.Fatalf("stream %d (seed %d) diverges: %v\n(input kept in %s)", k, seed0+uint64(k), err, filepath.Join(in, name))
		}
		totalRecords += len(goRecs)
	}
	t.Logf("%d streams, %d input lines, %d records: Go and Rust identical", n, totalLines, totalRecords)
}
