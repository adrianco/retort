package core

import (
	"bufio"
	"encoding/json"
	"fmt"
	"math"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"testing"
)

// The golden corpus (ADR 4) is produced by the Rust reference: corpus/<scenario>/input.jsonl
// and expected.jsonl. These tests decode both with the SPEC 7 encodings and require the Go
// filter to reproduce every output record. Floats are compared by bit pattern, all NaNs equal.

const corpusDir = "../../corpus"

// decodeFloat reads a SPEC 7 float: a JSON number or one of the strings for non-finite values.
func decodeFloat(v any) (float64, error) {
	switch x := v.(type) {
	case json.Number:
		return strconv.ParseFloat(string(x), 64)
	case string:
		switch x {
		case "NaN":
			return math.NaN(), nil
		case "+Inf", "Inf", "+Infinity":
			return math.Inf(1), nil
		case "-Inf", "-Infinity":
			return math.Inf(-1), nil
		}
		return strconv.ParseFloat(x, 64)
	}
	return 0, fmt.Errorf("expected a number, got %T", v)
}

// decodeID reads a series id: a JSON integer or a decimal string (ids above 2^53).
func decodeID(v any) (uint64, error) {
	switch x := v.(type) {
	case json.Number:
		return strconv.ParseUint(string(x), 10, 64)
	case string:
		return strconv.ParseUint(x, 10, 64)
	}
	return 0, fmt.Errorf("expected an id, got %T", v)
}

func decodeInt(v any) (int64, error) {
	n, ok := v.(json.Number)
	if !ok {
		return 0, fmt.Errorf("expected an integer, got %T", v)
	}
	return n.Int64()
}

func decodeU(v any) (uint64, error) {
	n, ok := v.(json.Number)
	if !ok {
		return 0, fmt.Errorf("expected an unsigned integer, got %T", v)
	}
	return strconv.ParseUint(string(n), 10, 64)
}

func decodeLine(line []byte) (map[string]any, error) {
	dec := json.NewDecoder(strings.NewReader(string(line)))
	dec.UseNumber()
	var m map[string]any
	if err := dec.Decode(&m); err != nil {
		return nil, err
	}
	return m, nil
}

func field(m map[string]any, key string) (any, error) {
	v, ok := m[key]
	if !ok {
		return nil, fmt.Errorf("missing field %q", key)
	}
	return v, nil
}

// decodeConfig reads a SPEC 7 CFG object; absent fields keep the SPEC 4 defaults.
func decodeConfig(v any) (SeriesConfig, error) {
	m, ok := v.(map[string]any)
	if !ok {
		return SeriesConfig{}, fmt.Errorf("config is %T", v)
	}
	c := DefaultSeriesConfig()
	var err error
	for k, raw := range m {
		switch k {
		case "expected_interval_ns":
			c.ExpectedIntervalNs, err = decodeInt(raw)
		case "stale_factor":
			var u uint64
			u, err = decodeU(raw)
			c.StaleFactor = uint32(u)
		case "infrequent_factor":
			var u uint64
			u, err = decodeU(raw)
			c.InfrequentFactor = uint32(u)
		case "min":
			c.Min, err = decodeFloat(raw)
		case "max":
			c.Max, err = decodeFloat(raw)
		case "nonneg":
			c.Nonneg, err = raw.(bool), nil
		case "counter":
			c.Counter, err = raw.(bool), nil
		case "max_step":
			c.MaxStep, err = decodeFloat(raw)
		case "max_lag_ns":
			c.MaxLagNs, err = decodeInt(raw)
		case "budget":
			var u uint64
			u, err = decodeU(raw)
			c.Budget = uint32(u)
		case "sample_keep":
			var u uint64
			u, err = decodeU(raw)
			c.SampleKeep = uint32(u)
		}
		if err != nil {
			return c, fmt.Errorf("config field %s: %w", k, err)
		}
	}
	return c, nil
}

func decodeTable(m map[string]any) (TableSpec, error) {
	var t TableSpec
	if v, ok := m["version"]; ok {
		u, err := decodeU(v)
		if err != nil {
			return t, err
		}
		t.Version = uint16(u)
	}
	if v, ok := m["cold_valid_until_ns"]; ok && v != nil {
		n, err := decodeInt(v)
		if err != nil {
			return t, err
		}
		t.ColdValidUntilNs = &n
	}
	var err error
	if v, ok := m["default"]; ok {
		if t.Default, err = decodeConfig(v); err != nil {
			return t, err
		}
	} else {
		t.Default = DefaultSeriesConfig()
	}
	if arr, ok := m["classes"].([]any); ok {
		for _, c := range arr {
			cfg, err := decodeConfig(c)
			if err != nil {
				return t, err
			}
			t.Classes = append(t.Classes, cfg)
		}
	}
	if sm, ok := m["series"].(map[string]any); ok {
		for k, e := range sm {
			id, err := strconv.ParseUint(k, 10, 64)
			if err != nil {
				return t, err
			}
			em := e.(map[string]any)
			var entry Entry
			if c, ok := em["config"]; ok {
				cfg, err := decodeConfig(c)
				if err != nil {
					return t, err
				}
				entry.Config = &cfg
			} else {
				ci, err := decodeU(em["class"])
				if err != nil {
					return t, err
				}
				entry.Class = int(ci)
			}
			t.Series = append(t.Series, SeriesEntry{ID: id, Entry: entry})
		}
	}
	if cm, ok := m["clusters"].(map[string]any); ok {
		for k, c := range cm {
			id, err := strconv.ParseUint(k, 10, 64)
			if err != nil {
				return t, err
			}
			cl, err := decodeU(c)
			if err != nil {
				return t, err
			}
			t.Clusters = append(t.Clusters, ClusterEntry{ID: id, Cluster: uint32(cl)})
		}
	}
	if fm, ok := m["cold_flags"].(map[string]any); ok {
		for k, f := range fm {
			id, err := strconv.ParseUint(k, 10, 64)
			if err != nil {
				return t, err
			}
			bits, err := decodeU(f)
			if err != nil {
				return t, err
			}
			t.ColdFlags = append(t.ColdFlags, ColdEntry{ID: id, Flags: uint16(bits)})
		}
	}
	return t, nil
}

// goldenInput is one decoded input line. Exactly one of the fields is meaningful per kind.
type goldenInput struct {
	kind   string
	engine EngineConfig
	table  TableSpec
	sample Sample
	now    int64
	series uint64
}

func decodeInputLine(line []byte) (goldenInput, error) {
	m, err := decodeLine(line)
	if err != nil {
		return goldenInput{}, err
	}
	kind, _ := m["type"].(string)
	in := goldenInput{kind: kind}
	switch kind {
	case "config":
		in.engine = DefaultEngineConfig()
		if in.engine.WindowNs, err = decodeInt(m["window_ns"]); err != nil {
			return in, err
		}
		if v, ok := m["global_budget"]; ok {
			g, err := decodeU(v)
			if err != nil {
				return in, err
			}
			in.engine.GlobalBudget = uint32(g)
		}
		n, err := decodeU(m["max_series"])
		if err != nil {
			return in, err
		}
		in.engine.MaxSeries = int(n)
	case "table":
		in.table, err = decodeTable(m)
	case "sample":
		s := Sample{}
		if s.Series, err = decodeID(m["series"]); err != nil {
			return in, err
		}
		if s.Seq, err = decodeU(m["seq"]); err != nil {
			return in, err
		}
		if s.EventNs, err = decodeInt(m["event_ns"]); err != nil {
			return in, err
		}
		if s.ArrivalNs, err = decodeInt(m["arrival_ns"]); err != nil {
			return in, err
		}
		if s.Value, err = decodeFloat(m["value"]); err != nil {
			return in, err
		}
		in.sample = s
	case "tick":
		in.now, err = decodeInt(m["now_ns"])
	case "retire":
		in.series, err = decodeID(m["series"])
	case "flush":
	default:
		err = fmt.Errorf("unknown input record type %q", kind)
	}
	return in, err
}

// decodeRecord reads one expected output line into a Record and its wire hex.
func decodeRecord(line []byte) (Record, string, error) {
	m, err := decodeLine(line)
	if err != nil {
		return Record{}, "", err
	}
	var r Record
	kind, _ := m["kind"].(string)
	switch kind {
	case "sample":
		r.Kind = KindSample
	case "run":
		r.Kind = KindRun
	case "summary":
		r.Kind = KindSummary
	case "missing":
		r.Kind = KindMissing
	default:
		return r, "", fmt.Errorf("unknown kind %q", kind)
	}
	if r.Series, err = decodeID(m["series"]); err != nil {
		return r, "", err
	}
	if r.SeqFirst, err = decodeU(m["seq_first"]); err != nil {
		return r, "", err
	}
	if r.SeqLast, err = decodeU(m["seq_last"]); err != nil {
		return r, "", err
	}
	if r.TFirstNs, err = decodeInt(m["t_first_ns"]); err != nil {
		return r, "", err
	}
	if r.TLastNs, err = decodeInt(m["t_last_ns"]); err != nil {
		return r, "", err
	}
	for _, p := range []struct {
		key string
		dst *float64
	}{{"value", &r.Value}, {"min", &r.Min}, {"max", &r.Max}, {"sum", &r.Sum}} {
		if *p.dst, err = decodeFloat(m[p.key]); err != nil {
			return r, "", fmt.Errorf("%s: %w", p.key, err)
		}
	}
	vm := m["verdict"].(map[string]any)
	var v Verdict
	get := func(k string) uint64 {
		u, e := decodeU(vm[k])
		if e != nil && err == nil {
			err = e
		}
		return u
	}
	v.Confidence = uint8(get("confidence"))
	v.Action = uint8(get("action"))
	v.Flags = uint16(get("flags"))
	v.Suppressed = uint32(get("suppressed"))
	v.LagMs = uint32(get("lag_ms"))
	v.FormatVersion = uint8(get("format_version"))
	v.Rung = uint8(get("rung"))
	v.ThresholdVersion = uint16(get("threshold_version"))
	if err != nil {
		return r, "", err
	}
	r.Verdict = v
	if sk, ok := m["sketch"].([]any); ok {
		for _, b := range sk {
			pair := b.([]any)
			k, err := decodeU(pair[0])
			if err != nil {
				return r, "", err
			}
			c, err := decodeU(pair[1])
			if err != nil {
				return r, "", err
			}
			r.Sketch.n++
			r.Sketch.keys[r.Sketch.n-1] = uint16(k)
			r.Sketch.counts[r.Sketch.n-1] = c
		}
	}
	wire, _ := m["wire"].(string)
	return r, wire, nil
}

// sameRecord compares two records field by field (ADR 4), floats by bit pattern.
func sameRecord(a, b Record) error {
	switch {
	case a.Kind != b.Kind:
		return fmt.Errorf("kind %v vs %v", a.Kind, b.Kind)
	case a.Series != b.Series:
		return fmt.Errorf("series %d vs %d", a.Series, b.Series)
	case a.SeqFirst != b.SeqFirst || a.SeqLast != b.SeqLast:
		return fmt.Errorf("seq %d..%d vs %d..%d", a.SeqFirst, a.SeqLast, b.SeqFirst, b.SeqLast)
	case a.TFirstNs != b.TFirstNs || a.TLastNs != b.TLastNs:
		return fmt.Errorf("time %d..%d vs %d..%d", a.TFirstNs, a.TLastNs, b.TFirstNs, b.TLastNs)
	case !bitsEq(a.Value, b.Value) || !bitsEq(a.Min, b.Min) || !bitsEq(a.Max, b.Max) || !bitsEq(a.Sum, b.Sum):
		return fmt.Errorf("values %v/%v/%v/%v vs %v/%v/%v/%v", a.Value, a.Min, a.Max, a.Sum, b.Value, b.Min, b.Max, b.Sum)
	case a.Verdict != b.Verdict:
		return fmt.Errorf("verdict %+v vs %+v", a.Verdict, b.Verdict)
	case a.Sketch.Len() != b.Sketch.Len() || !sameBuckets(a.Sketch.Buckets(), b.Sketch.Buckets()):
		return fmt.Errorf("sketch %v vs %v", a.Sketch.Buckets(), b.Sketch.Buckets())
	}
	return nil
}

func bitsEq(a, b float64) bool {
	if math.IsNaN(a) && math.IsNaN(b) {
		return true
	}
	return math.Float64bits(a) == math.Float64bits(b)
}

func sameBuckets(a, b []Bucket) bool {
	if len(a) != len(b) {
		return false
	}
	for i := range a {
		if a[i] != b[i] {
			return false
		}
	}
	return true
}

func readLines(path string) ([][]byte, error) {
	f, err := os.Open(path)
	if err != nil {
		return nil, err
	}
	defer f.Close()
	var lines [][]byte
	sc := bufio.NewScanner(f)
	sc.Buffer(make([]byte, 1<<20), 1<<26)
	for sc.Scan() {
		if len(sc.Bytes()) > 0 {
			lines = append(lines, append([]byte(nil), sc.Bytes()...))
		}
	}
	return lines, sc.Err()
}

// runStream feeds decoded input records to a filter exactly as the Rust simulator runner does
// (crates/plausibility-sim/src/runner.rs): a leading config record sets the engine.
func runStream(inputs []goldenInput) ([]Record, error) {
	engine := DefaultEngineConfig()
	rest := inputs
	if len(inputs) > 0 && inputs[0].kind == "config" {
		engine = inputs[0].engine
		rest = inputs[1:]
	}
	f, err := NewFilter(engine)
	if err != nil {
		return nil, err
	}
	var out SliceSink
	for n, in := range rest {
		switch in.kind {
		case "config":
			return nil, fmt.Errorf("config record at position %d after the first", n+1)
		case "table":
			// A rejected table keeps the previous one in force (fail open, ADR 7).
			_ = f.InstallTable(in.table)
		case "sample":
			f.Observe(in.sample, &out)
		case "tick":
			f.Tick(in.now, &out)
		case "retire":
			f.Retire(in.series, &out)
		case "flush":
			f.Flush(&out)
		}
	}
	return out, nil
}

// TestGoldenCorpus requires the Go hot path to reproduce the Rust reference output on every
// scenario of the golden corpus (ADR 4, layer 1).
func TestGoldenCorpus(t *testing.T) {
	dirs, err := filepath.Glob(filepath.Join(corpusDir, "*", "input.jsonl"))
	if err != nil {
		t.Fatal(err)
	}
	if len(dirs) == 0 {
		t.Fatalf("no golden corpus under %s; run `cargo run -q -p plausibility-sim -- corpus update` from the repository root", corpusDir)
	}
	for _, inPath := range dirs {
		dir := filepath.Dir(inPath)
		name := filepath.Base(dir)
		t.Run(name, func(t *testing.T) {
			inLines, err := readLines(inPath)
			if err != nil {
				t.Fatal(err)
			}
			var inputs []goldenInput
			for i, l := range inLines {
				in, err := decodeInputLine(l)
				if err != nil {
					t.Fatalf("input line %d: %v", i+1, err)
				}
				inputs = append(inputs, in)
			}
			got, err := runStream(inputs)
			if err != nil {
				t.Fatal(err)
			}
			wantLines, err := readLines(filepath.Join(dir, "expected.jsonl"))
			if err != nil {
				t.Fatal(err)
			}
			if len(got) != len(wantLines) {
				t.Fatalf("record counts differ: go %d, rust %d", len(got), len(wantLines))
			}
			for i, l := range wantLines {
				want, wire, err := decodeRecord(l)
				if err != nil {
					t.Fatalf("expected line %d: %v", i+1, err)
				}
				if err := sameRecord(got[i], want); err != nil {
					t.Fatalf("record %d differs: %v\n  go:   %+v\n  rust: %s", i+1, err, got[i], l)
				}
				if wb := got[i].Verdict.Bytes(); fmt.Sprintf("%x", wb[:]) != wire {
					t.Fatalf("record %d wire bytes differ: go %x, rust %s", i+1, wb, wire)
				}
			}
		})
	}
}
