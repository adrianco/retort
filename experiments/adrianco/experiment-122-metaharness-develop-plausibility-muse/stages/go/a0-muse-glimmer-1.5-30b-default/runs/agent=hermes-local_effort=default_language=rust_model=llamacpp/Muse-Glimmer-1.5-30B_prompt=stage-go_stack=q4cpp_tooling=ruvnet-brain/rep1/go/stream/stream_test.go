package stream

import (
	"bufio"
	"math"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"testing"

	"plausibility.local/plausibility/core"
)

func readLines(t *testing.T, path string) []string {
	t.Helper()
	f, err := os.Open(path)
	if err != nil {
		t.Fatal(err)
	}
	defer f.Close()
	var lines []string
	sc := bufio.NewScanner(f)
	sc.Buffer(make([]byte, 1024*1024), 64*1024*1024)
	for sc.Scan() {
		lines = append(lines, sc.Text())
	}
	if err := sc.Err(); err != nil {
		t.Fatal(err)
	}
	return lines
}

func f64Eq(a, b float64) bool {
	if math.IsNaN(a) && math.IsNaN(b) {
		return true
	}
	return math.Float64bits(a) == math.Float64bits(b)
}

func TestGoldenCorpus(t *testing.T) {
	manifest := map[string]int{}
	if data, err := os.ReadFile("../../corpus/manifest.tsv"); err == nil {
		for _, line := range strings.Split(strings.TrimSpace(string(data)), "\n") {
			parts := strings.Split(line, "\t")
			if len(parts) >= 8 && parts[0] != "scenario" {
				if n, err := strconv.Atoi(parts[7]); err == nil {
					manifest[parts[0]] = n
				}
			}
		}
	}
	entries, err := os.ReadDir("../../corpus")
	if err != nil {
		t.Skip("corpus missing")
	}
	found := 0
	for _, e := range entries {
		if !e.IsDir() {
			continue
		}
		dir := filepath.Join("../../corpus", e.Name())
		inPath := filepath.Join(dir, "input.jsonl")
		expPath := filepath.Join(dir, "expected.jsonl")
		if _, err := os.Stat(inPath); err != nil {
			continue
		}
		if _, err := os.Stat(expPath); err != nil {
			continue
		}
		found++
		input := readLines(t, inPath)
		expectedLines := readLines(t, expPath)
		gotLines, err := RunLines(72, core.DefaultTable(0), input)
		if err != nil {
			t.Fatalf("%s: RunLines: %v", e.Name(), err)
		}
		if len(gotLines) != len(expectedLines) {
			t.Fatalf("%s: record count got %d want %d", e.Name(), len(gotLines), len(expectedLines))
		}
		if want, ok := manifest[e.Name()]; ok && want != len(expectedLines) {
			t.Fatalf("%s: manifest expected_records %d but file has %d", e.Name(), want, len(expectedLines))
		}
		for i := range gotLines {
			g, err := ParseRecord(gotLines[i])
			if err != nil {
				t.Fatalf("%s line %d: parse got: %v (%s)", e.Name(), i+1, err, gotLines[i])
			}
			w, err := ParseRecord(expectedLines[i])
			if err != nil {
				t.Fatalf("%s line %d: parse expected: %v", e.Name(), i+1, err)
			}
			cmp := func(field string, geq bool) {
				if !geq {
					t.Fatalf("%s line %d field %s: got %+v want %+v", e.Name(), i+1, field, g, w)
				}
			}
			cmp("kind", g.Kind == w.Kind)
			cmp("series", g.Series == w.Series)
			cmp("first_seq", g.FirstSeq == w.FirstSeq)
			cmp("last_seq", g.LastSeq == w.LastSeq)
			cmp("first_event_ns", g.FirstEventNs == w.FirstEventNs)
			cmp("last_event_ns", g.LastEventNs == w.LastEventNs)
			cmp("first_arrival_ns", g.FirstArrivalNs == w.FirstArrivalNs)
			cmp("last_arrival_ns", g.LastArrivalNs == w.LastArrivalNs)
			cmp("value", f64Eq(g.Value, w.Value))
			cmp("count", g.Count == w.Count)
			cmp("sum", f64Eq(g.Sum, w.Sum))
			cmp("min", f64Eq(g.Min, w.Min))
			cmp("max", f64Eq(g.Max, w.Max))
			skEq := len(g.Sketch) == len(w.Sketch)
			if skEq {
				for j := range g.Sketch {
					if g.Sketch[j] != w.Sketch[j] {
						skEq = false
						break
					}
				}
			}
			cmp("sketch", skEq)
			cmp("confidence", g.Confidence == w.Confidence)
			cmp("action", g.Action == w.Action)
			cmp("flags", g.Flags == w.Flags)
			cmp("suppressed", g.Suppressed == w.Suppressed)
			cmp("lag_ms", g.LagMs == w.LagMs)
			cmp("format_version", g.FormatVersion == w.FormatVersion)
			cmp("rung", g.Rung == w.Rung)
			cmp("threshold_version", g.ThresholdVersion == w.ThresholdVersion)
		}
	}
	if found == 0 {
		t.Skip("no corpus scenarios found")
	}
	t.Logf("golden scenarios: %d", found)
}

func TestParseItemBasics(t *testing.T) {
	it, err := ParseItem(`{"type":"tick","now_ns":"12"}`)
	if err != nil || it.Kind != ItemTick || it.NowNs != 12 {
		t.Fatalf("tick %+v %v", it, err)
	}
	if _, err := ParseItem(`{"type":"retire","series":-1}`); err == nil {
		t.Fatal("expected retire error")
	}
	if _, err := ParseItem(`{"type":"nope"}`); err == nil {
		t.Fatal("expected unknown type error")
	}
	// big ints as strings
	it, err = ParseItem(`{"type":"sample","series":"18446744073709551612","seq":1152921504606846976,"event_ns":-5,"arrival_ns":9007199254740993,"value":"NaN"}`)
	if err != nil || it.Sample.Series != 18446744073709551612 || it.Sample.Seq != 1152921504606846976 || !math.IsNaN(it.Sample.Value) {
		t.Fatalf("big sample %+v %v", it, err)
	}
}

func TestSpikeLadderAndMissing(t *testing.T) {
	// Small budget so rung climbs: budget=2, window 10s, keep=2.
	b := core.NewTableBuilder(1)
	b.Default.Budget = 2
	b.Default.ExpectedIntervalNs = 10000000000
	b.Params.WindowNs = 10000000000
	b.Params.SampleKeep = 2
	tab, err := b.Build()
	if err != nil {
		t.Fatal(err)
	}
	f := core.New(tab, 10)
	var recs []core.Record
	sink := func(r core.Record) { recs = append(recs, r) }
	// 20 identical rapid samples, same window: rung 0 ->1 (<=8) ->2 (<=32) ... counts: >2 rung1, >8 rung2, >32 rung3 not reached.
	// Use varying values so rung1 does not collapse all; use distinct values.
	for i := 0; i < 20; i++ {
		f.Observe(core.Sample{Series: 1, Seq: uint64(i + 1), EventNs: int64(i * 1000000), ArrivalNs: int64(i * 1000000), Value: float64(i)}, sink)
	}
	// Tick past deadline: last arrival 19ms + 6*expected(10s)=~60s -> tick 100s should emit missing.
	f.Tick(100*1000000000, sink)
	f.Flush(sink)
	if len(recs) == 0 {
		t.Fatal("no records")
	}
	// At least one summary (rung 2) and one missing.
	var hasSummary, hasMissing bool
	for _, r := range recs {
		if r.Kind == core.KindSummary {
			hasSummary = true
		}
		if r.Kind == core.KindMissing {
			hasMissing = true
			if r.Count != 1 || !math.IsNaN(r.Value) || r.Verdict.Confidence != 0 {
				t.Fatalf("bad missing %+v", r)
			}
		}
	}
	if !hasSummary || !hasMissing {
		t.Fatalf("hasSummary=%v hasMissing=%v recs=%+v", hasSummary, hasMissing, recs)
	}
	if f.Stats().Missing != 1 {
		t.Fatalf("missing stat %v", f.Stats())
	}
	// Spike to rung 3: new filter budget 1, 40 rapid distinct samples in one window -> rung3 ( >16 )
	b2 := core.NewTableBuilder(1)
	b2.Default.Budget = 1
	b2.Default.ExpectedIntervalNs = 10000000000
	b2.Params.WindowNs = 10000000000
	b2.Params.SampleKeep = 2
	tab2, _ := b2.Build()
	f2 := core.New(tab2, 10)
	var recs2 []core.Record
	for i := 0; i < 40; i++ {
		f2.Observe(core.Sample{Series: 9, Seq: uint64(i + 1), EventNs: int64(i), ArrivalNs: int64(i), Value: float64(i)}, func(r core.Record) { recs2 = append(recs2, r) })
	}
	f2.Flush(func(r core.Record) { recs2 = append(recs2, r) })
	var hasRung3 bool
	for _, r := range recs2 {
		if r.Verdict.Rung == 3 {
			hasRung3 = true
		}
	}
	if !hasRung3 {
		t.Fatalf("expected rung 3, recs=%+v", recs2)
	}
}
