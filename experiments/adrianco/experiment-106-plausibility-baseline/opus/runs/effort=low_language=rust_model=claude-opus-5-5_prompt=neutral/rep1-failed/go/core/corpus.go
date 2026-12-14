package core

import (
	"bufio"
	"bytes"
	"encoding/json"
	"fmt"
	"io"
	"math"
	"strconv"
)

// Op is one line of an input stream (SPEC.md §8).
type Op struct {
	Kind      string // init, table, sample, tick, flush
	MaxSeries int
	Table     Table
	Sample    Sample
	Version   uint32
	NowNs     int64
}

func parseF64(v any) (float64, error) {
	switch x := v.(type) {
	case json.Number:
		return strconv.ParseFloat(string(x), 64)
	case string:
		switch x {
		case "NaN":
			return math.NaN(), nil
		case "+Inf", "Inf":
			return math.Inf(1), nil
		case "-Inf":
			return math.Inf(-1), nil
		}
		return strconv.ParseFloat(x, 64)
	}
	return 0, fmt.Errorf("expected float, got %T", v)
}

func parseU64(v any) (uint64, error) {
	switch x := v.(type) {
	case json.Number:
		return strconv.ParseUint(string(x), 10, 64)
	case string:
		return strconv.ParseUint(x, 10, 64)
	}
	return 0, fmt.Errorf("expected u64, got %T", v)
}

func parseI64(v any) (int64, error) {
	switch x := v.(type) {
	case json.Number:
		return strconv.ParseInt(string(x), 10, 64)
	case string:
		return strconv.ParseInt(x, 10, 64)
	}
	return 0, fmt.Errorf("expected i64, got %T", v)
}

type errs struct{ err error }

func (e *errs) f(m map[string]any, k string) float64 {
	v, ok := m[k]
	if !ok {
		e.set(fmt.Errorf("missing %s", k))
		return 0
	}
	x, err := parseF64(v)
	e.set(err)
	return x
}
func (e *errs) u(m map[string]any, k string) uint64 {
	v, ok := m[k]
	if !ok {
		e.set(fmt.Errorf("missing %s", k))
		return 0
	}
	x, err := parseU64(v)
	e.set(err)
	return x
}
func (e *errs) i(m map[string]any, k string) int64 {
	v, ok := m[k]
	if !ok {
		e.set(fmt.Errorf("missing %s", k))
		return 0
	}
	x, err := parseI64(v)
	e.set(err)
	return x
}
func (e *errs) set(err error) {
	if err != nil && e.err == nil {
		e.err = err
	}
}

func parseSeriesConfig(m map[string]any, base SeriesConfig) (SeriesConfig, error) {
	c := base
	var e errs
	if _, ok := m["expected_interval_ns"]; ok {
		c.ExpectedIntervalNs = e.i(m, "expected_interval_ns")
	}
	if k, ok := m["kind"]; ok {
		switch k {
		case "counter":
			c.Kind = Counter
		case "gauge":
			c.Kind = Gauge
		default:
			return c, fmt.Errorf("bad kind %v", k)
		}
	}
	if _, ok := m["min"]; ok {
		c.Min = e.f(m, "min")
	}
	if _, ok := m["max"]; ok {
		c.Max = e.f(m, "max")
	}
	if _, ok := m["max_step"]; ok {
		c.MaxStep = e.f(m, "max_step")
	}
	if _, ok := m["lag_limit_ns"]; ok {
		c.LagLimitNs = e.i(m, "lag_limit_ns")
	}
	if _, ok := m["budget"]; ok {
		c.Budget = uint32(e.u(m, "budget"))
	}
	if _, ok := m["cold_flags"]; ok {
		c.ColdFlags = uint16(e.u(m, "cold_flags"))
	}
	return c, e.err
}

// ParseTable reads a `table` op; missing fields take SPEC defaults and
// per-series entries inherit unspecified fields from `default`.
func ParseTable(m map[string]any) (Table, error) {
	t := DefaultTable()
	var e errs
	if _, ok := m["version"]; ok {
		t.Version = uint16(e.u(m, "version"))
	}
	if _, ok := m["window_ns"]; ok {
		t.WindowNs = e.i(m, "window_ns")
	}
	if _, ok := m["global_budget"]; ok {
		t.GlobalBudget = e.u(m, "global_budget")
	}
	if _, ok := m["sample_keep"]; ok {
		t.SampleKeep = uint32(e.u(m, "sample_keep"))
	}
	if _, ok := m["stale_mult"]; ok {
		t.StaleMult = e.i(m, "stale_mult")
	}
	if _, ok := m["infrequent_mult"]; ok {
		t.InfrequentMult = e.i(m, "infrequent_mult")
	}
	if v, ok := m["cold_enabled"]; ok {
		b, isBool := v.(bool)
		if !isBool {
			return t, fmt.Errorf("bad cold_enabled")
		}
		t.ColdEnabled = b
	}
	if _, ok := m["cold_valid_until_ns"]; ok {
		t.ColdValidUntilNs = e.i(m, "cold_valid_until_ns")
	}
	if d, ok := m["default"].(map[string]any); ok {
		c, err := parseSeriesConfig(d, DefaultSeriesConfig())
		e.set(err)
		t.Default = c
	}
	if arr, ok := m["series"].([]any); ok {
		for _, x := range arr {
			em, ok := x.(map[string]any)
			if !ok {
				return t, fmt.Errorf("series entry not an object")
			}
			c, err := parseSeriesConfig(em, t.Default)
			e.set(err)
			t.Series = append(t.Series, SeriesOverride{ID: e.u(em, "id"), Cfg: c})
		}
	}
	return t.Normalise(), e.err
}

func decode(line []byte) (map[string]any, error) {
	d := json.NewDecoder(bytes.NewReader(line))
	d.UseNumber()
	var m map[string]any
	err := d.Decode(&m)
	return m, err
}

func decodeAny(line []byte) (any, error) {
	d := json.NewDecoder(bytes.NewReader(line))
	d.UseNumber()
	var v any
	err := d.Decode(&v)
	return v, err
}

func OpFromMap(m map[string]any) (Op, error) {
	var e errs
	switch m["op"] {
	case "init":
		return Op{Kind: "init", MaxSeries: int(e.u(m, "max_series"))}, e.err
	case "table":
		t, err := ParseTable(m)
		return Op{Kind: "table", Table: t}, err
	case "sample":
		s := Sample{Series: e.u(m, "series"), EventNs: e.i(m, "event_ns"), ArrivalNs: e.i(m, "arrival_ns"), Value: e.f(m, "value")}
		if q, ok := m["seq"]; ok && q != nil {
			s.HasSeq = true
			s.Seq = e.u(m, "seq")
		}
		ver := uint32(1)
		if _, ok := m["version"]; ok {
			ver = uint32(e.u(m, "version"))
		}
		return Op{Kind: "sample", Sample: s, Version: ver}, e.err
	case "tick":
		return Op{Kind: "tick", NowNs: e.i(m, "now_ns")}, e.err
	case "flush":
		return Op{Kind: "flush"}, nil
	}
	return Op{}, fmt.Errorf("unknown op %v", m["op"])
}

func parseEnum(names []string, v any) (int, error) {
	for i, n := range names {
		if n == v {
			return i, nil
		}
	}
	return 0, fmt.Errorf("bad enum value %v", v)
}

func RecordFromMap(m map[string]any) (Record, error) {
	var e errs
	var r Record
	k, err := parseEnum(kindNames[:], m["kind"])
	e.set(err)
	a, err := parseEnum(actionNames[:], m["action"])
	e.set(err)
	rg, err := parseEnum(rungNames[:], m["rung"])
	e.set(err)
	r.Kind = RecordKind(k)
	r.Series = e.u(m, "series")
	r.FirstNs = e.i(m, "first_ns")
	r.LastNs = e.i(m, "last_ns")
	r.Count = uint32(e.u(m, "count"))
	r.Sum, r.Min, r.Max, r.Last = e.f(m, "sum"), e.f(m, "min"), e.f(m, "max"), e.f(m, "last")
	r.Verdict = Verdict{
		Confidence: uint8(e.u(m, "confidence")), Action: Action(a), Flags: uint16(e.u(m, "flags")),
		Suppressed: uint32(e.u(m, "suppressed")), LagMs: uint32(e.u(m, "lag_ms")),
		FormatVersion: uint8(e.u(m, "format_version")), Rung: Rung(rg),
		ThresholdVersion: uint16(e.u(m, "threshold_version")),
	}
	if sk, ok := m["sketch"].([]any); ok {
		for i, b := range sk {
			if i >= SketchCap {
				break
			}
			p, _ := b.([]any)
			if len(p) != 2 {
				return r, fmt.Errorf("bad sketch bucket")
			}
			idx, err1 := parseI64(p[0])
			cnt, err2 := parseU64(p[1])
			e.set(err1)
			e.set(err2)
			r.Sketch.Buckets[i] = Bucket{int32(idx), uint32(cnt)}
			r.Sketch.Len = uint8(i + 1)
		}
	}
	return r, e.err
}

func readLines(rd io.Reader, fn func([]byte) error) error {
	sc := bufio.NewScanner(rd)
	sc.Buffer(make([]byte, 1<<20), 1<<30)
	n := 0
	for sc.Scan() {
		n++
		line := bytes.TrimSpace(sc.Bytes())
		if len(line) == 0 {
			continue
		}
		if err := fn(line); err != nil {
			return fmt.Errorf("line %d: %w", n, err)
		}
	}
	return sc.Err()
}

func ReadOps(rd io.Reader) ([]Op, error) {
	var ops []Op
	err := readLines(rd, func(l []byte) error {
		m, err := decode(l)
		if err != nil {
			return err
		}
		op, err := OpFromMap(m)
		ops = append(ops, op)
		return err
	})
	return ops, err
}

func ReadRecords(rd io.Reader) ([]Record, error) {
	var recs []Record
	err := readLines(rd, func(l []byte) error {
		m, err := decode(l)
		if err != nil {
			return err
		}
		r, err := RecordFromMap(m)
		recs = append(recs, r)
		return err
	})
	return recs, err
}

// ReadStreams reads one JSON array per line, decoding each element with fn.
func ReadStreams[T any](rd io.Reader, fn func(map[string]any) (T, error)) ([][]T, error) {
	var out [][]T
	err := readLines(rd, func(l []byte) error {
		v, err := decodeAny(l)
		if err != nil {
			return err
		}
		arr, ok := v.([]any)
		if !ok {
			return fmt.Errorf("line is not an array")
		}
		row := make([]T, 0, len(arr))
		for _, x := range arr {
			m, ok := x.(map[string]any)
			if !ok {
				return fmt.Errorf("element is not an object")
			}
			t, err := fn(m)
			if err != nil {
				return err
			}
			row = append(row, t)
		}
		out = append(out, row)
		return nil
	})
	return out, err
}

// RunOps drives a fresh filter over an op stream, as the Rust runner does.
func RunOps(ops []Op) []Record {
	var out []Record
	sink := func(r *Record) { out = append(out, *r) }
	var f *Filter
	pending := DefaultTable()
	for i := range ops {
		op := &ops[i]
		switch op.Kind {
		case "init":
			f = New(op.MaxSeries, pending)
		case "table":
			if f != nil {
				t := op.Table
				f.SetTable(&t)
			} else {
				pending = op.Table
			}
		case "sample":
			if f == nil {
				f = New(100_000, pending)
			}
			f.Observe(&op.Sample, sink)
		case "tick":
			if f != nil {
				f.Tick(op.NowNs, sink)
			}
		case "flush":
			if f != nil {
				f.Flush(sink)
			}
		}
	}
	return out
}

func feq(a, b float64) bool {
	return (math.IsNaN(a) && math.IsNaN(b)) || math.Float64bits(a) == math.Float64bits(b)
}

// RecordsEqual compares field by field, f64 by bit pattern with all NaNs equal (ADR 4).
func RecordsEqual(a, b *Record) bool {
	if a.Kind != b.Kind || a.Series != b.Series || a.FirstNs != b.FirstNs || a.LastNs != b.LastNs ||
		a.Count != b.Count || !feq(a.Sum, b.Sum) || !feq(a.Min, b.Min) || !feq(a.Max, b.Max) ||
		!feq(a.Last, b.Last) || a.Verdict != b.Verdict || a.Sketch.Len != b.Sketch.Len {
		return false
	}
	for i := 0; i < int(a.Sketch.Len); i++ {
		if a.Sketch.Buckets[i] != b.Sketch.Buckets[i] {
			return false
		}
	}
	return true
}

// Diff returns a description of the first difference, or "".
func Diff(got, want []Record) string {
	for i := range got {
		if i >= len(want) {
			break
		}
		if !RecordsEqual(&got[i], &want[i]) {
			return fmt.Sprintf("record %d differs:\n got  %+v\n want %+v", i, got[i], want[i])
		}
	}
	if len(got) != len(want) {
		return fmt.Sprintf("length differs: got %d want %d", len(got), len(want))
	}
	return ""
}
