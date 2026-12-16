package core

import (
	"bufio"
	"encoding/json"
	"fmt"
	"io"
	"math"
	"strconv"
	"strings"
)

// Line is one parsed line of the JSON Lines input stream (SPEC.md 7.1).
type Line struct {
	Type      string
	Table     ThresholdTable
	MaxSeries uint64
	Series    uint64
	Name      string
	Config    SeriesConfig
	Sample    Sample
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
		case "+Inf":
			return math.Inf(1), nil
		case "-Inf":
			return math.Inf(-1), nil
		}
	}
	return 0, fmt.Errorf("bad float %v", v)
}

type obj map[string]any

func (m obj) i64(k string) (int64, error) {
	n, ok := m[k].(json.Number)
	if !ok {
		return 0, fmt.Errorf("field %s not an integer", k)
	}
	return strconv.ParseInt(string(n), 10, 64)
}

func (m obj) u64(k string) (uint64, error) {
	switch x := m[k].(type) {
	case string:
		return strconv.ParseUint(x, 10, 64)
	case json.Number:
		return strconv.ParseUint(string(x), 10, 64)
	}
	return 0, fmt.Errorf("field %s not a u64", k)
}

func (m obj) f64(k string) (float64, error) {
	v, ok := m[k]
	if !ok {
		return 0, fmt.Errorf("missing field %s", k)
	}
	return parseF64(v)
}

func (m obj) str(k string) (string, error) {
	s, ok := m[k].(string)
	if !ok {
		return "", fmt.Errorf("field %s not a string", k)
	}
	return s, nil
}

func decodeObj(line string) (obj, error) {
	dec := json.NewDecoder(strings.NewReader(line))
	dec.UseNumber()
	var m obj
	if err := dec.Decode(&m); err != nil {
		return nil, err
	}
	return m, nil
}

// errs collects the first error of a sequence of field reads.
type errs struct{ err error }

func (e *errs) i(m obj, k string) int64 {
	v, err := m.i64(k)
	if e.err == nil {
		e.err = err
	}
	return v
}
func (e *errs) u(m obj, k string) uint64 {
	v, err := m.u64(k)
	if e.err == nil {
		e.err = err
	}
	return v
}
func (e *errs) f(m obj, k string) float64 {
	v, err := m.f64(k)
	if e.err == nil {
		e.err = err
	}
	return v
}
func (e *errs) s(m obj, k string) string {
	v, err := m.str(k)
	if e.err == nil {
		e.err = err
	}
	return v
}

// ParseLine parses one input line.
func ParseLine(line string) (Line, error) {
	m, err := decodeObj(line)
	if err != nil {
		return Line{}, err
	}
	var e errs
	l := Line{Type: e.s(m, "type")}
	if e.err != nil {
		return l, e.err
	}
	switch l.Type {
	case "table":
		pa, ok := m["penalties"].([]any)
		if !ok || len(pa) != 12 {
			return l, fmt.Errorf("penalties must have 12 entries")
		}
		t := DefaultTable()
		for i, p := range pa {
			n, ok := p.(json.Number)
			if !ok {
				return l, fmt.Errorf("bad penalty")
			}
			u, err := strconv.ParseUint(string(n), 10, 8)
			if err != nil {
				return l, err
			}
			t.Penalties[i] = uint8(u)
		}
		t.Version = uint16(e.u(m, "version"))
		t.WindowNs = e.i(m, "window_ns")
		t.GlobalBudget = uint32(e.u(m, "global_budget"))
		t.SampleKeep = uint32(e.u(m, "sample_keep"))
		t.MissingFactor = e.i(m, "missing_factor")
		t.InfrequentFactor = e.i(m, "infrequent_factor")
		if e.s(m, "cold_mode") == "required" {
			t.ColdMode = ColdRequired
		}
		t.ColdValidUntilNs = e.i(m, "cold_valid_until_ns")
		l.Table = t
		l.MaxSeries = e.u(m, "max_series")
	case "series":
		l.Series = e.u(m, "series")
		l.Name = e.s(m, "name")
		k, ok := KindFromName(e.s(m, "kind"))
		if !ok && e.err == nil {
			e.err = fmt.Errorf("bad kind")
		}
		l.Config = SeriesConfig{
			Kind: k, ExpectedIntervalNs: e.i(m, "expected_interval_ns"),
			Min: e.f(m, "min"), Max: e.f(m, "max"), MaxStep: e.f(m, "max_step"),
			MaxLagNs: e.i(m, "max_lag_ns"), MaxSkewNs: e.i(m, "max_skew_ns"),
			Budget: uint32(e.u(m, "budget")),
		}
	case "sample":
		l.Sample = Sample{
			Series: e.u(m, "series"), EventNs: e.i(m, "event_ns"),
			ArrivalNs: e.i(m, "arrival_ns"), Value: e.f(m, "value"),
		}
		if m["seq"] != nil {
			l.Sample.HasSeq = true
			l.Sample.Seq = e.u(m, "seq")
		}
	case "tick":
		l.NowNs = e.i(m, "now_ns")
	case "flush":
	default:
		return l, fmt.Errorf("unknown line type %q", l.Type)
	}
	return l, e.err
}

// Runner drives a Filter from parsed input lines, as the corpus runner does.
type Runner struct {
	F *Filter
}

// Apply feeds one line to the filter.
func (r *Runner) Apply(l Line, out Sink) error {
	if l.Type == "table" {
		if r.F == nil {
			r.F = NewFilter(l.Table, int(l.MaxSeries))
		} else {
			r.F.SetTable(l.Table)
		}
		return nil
	}
	if r.F == nil {
		return fmt.Errorf("%s before table", l.Type)
	}
	switch l.Type {
	case "series":
		r.F.Register(l.Series, l.Config)
	case "sample":
		s := l.Sample
		r.F.Observe(&s, out)
	case "tick":
		r.F.Tick(l.NowNs, out)
	case "flush":
		r.F.Flush(out)
	}
	return nil
}

// RunStream runs the hot path over an input stream and collects the records.
func RunStream(in io.Reader) ([]Record, error) {
	var recs []Record
	var r Runner
	sc := bufio.NewScanner(in)
	sc.Buffer(make([]byte, 1<<20), 1<<26)
	n := 0
	for sc.Scan() {
		n++
		if strings.TrimSpace(sc.Text()) == "" {
			continue
		}
		l, err := ParseLine(sc.Text())
		if err != nil {
			return nil, fmt.Errorf("line %d: %w", n, err)
		}
		if err := r.Apply(l, func(rec *Record) { recs = append(recs, *rec) }); err != nil {
			return nil, fmt.Errorf("line %d: %w", n, err)
		}
	}
	return recs, sc.Err()
}

// ParseRecord parses one output record line (SPEC.md 7.2).
func ParseRecord(line string) (Record, error) {
	m, err := decodeObj(line)
	if err != nil {
		return Record{}, err
	}
	var e errs
	var r Record
	kind, ok := RecordKindFromName(e.s(m, "kind"))
	if !ok && e.err == nil {
		e.err = fmt.Errorf("bad kind")
	}
	r.Kind = kind
	r.Series = e.u(m, "series")
	r.TFirstNs, r.TLastNs, r.EventNs = e.i(m, "t_first_ns"), e.i(m, "t_last_ns"), e.i(m, "event_ns")
	r.Value, r.Sum, r.Min, r.Max = e.f(m, "value"), e.f(m, "sum"), e.f(m, "min"), e.f(m, "max")
	r.Count = uint32(e.u(m, "count"))
	sk, ok := m["sketch"].([]any)
	if !ok || len(sk) > SketchSlots {
		return r, fmt.Errorf("bad sketch")
	}
	for i, p := range sk {
		a, ok := p.([]any)
		if !ok || len(a) != 2 {
			return r, fmt.Errorf("bad sketch entry")
		}
		k, err1 := strconv.ParseInt(string(a[0].(json.Number)), 10, 32)
		c, err2 := strconv.ParseUint(string(a[1].(json.Number)), 10, 32)
		if err1 != nil || err2 != nil {
			return r, fmt.Errorf("bad sketch entry")
		}
		r.Sketch.Keys[i], r.Sketch.Counts[i] = int32(k), uint32(c)
		r.Sketch.Len++
	}
	act, ok1 := ActionFromName(e.s(m, "action"))
	rung, ok2 := RungFromName(e.s(m, "rung"))
	if !ok1 || !ok2 {
		return r, fmt.Errorf("bad action or rung")
	}
	r.Verdict = Verdict{
		Confidence: uint8(e.u(m, "confidence")), Action: act, Flags: uint16(e.u(m, "flags")),
		Suppressed: uint32(e.u(m, "suppressed")), LagMs: uint32(e.u(m, "lag_ms")),
		FormatVersion: uint8(e.u(m, "format_version")), Rung: rung,
		ThresholdVersion: uint16(e.u(m, "threshold_version")),
	}
	return r, e.err
}

// ParseRecords reads a JSON Lines file of records.
func ParseRecords(in io.Reader) ([]Record, error) {
	var recs []Record
	sc := bufio.NewScanner(in)
	sc.Buffer(make([]byte, 1<<20), 1<<26)
	n := 0
	for sc.Scan() {
		n++
		if strings.TrimSpace(sc.Text()) == "" {
			continue
		}
		r, err := ParseRecord(sc.Text())
		if err != nil {
			return nil, fmt.Errorf("line %d: %w", n, err)
		}
		recs = append(recs, r)
	}
	return recs, sc.Err()
}

func f64Same(a, b float64) bool {
	return (math.IsNaN(a) && math.IsNaN(b)) || math.Float64bits(a) == math.Float64bits(b)
}

// RecordDiff returns the name of the first differing field, or "" (ADR 4).
func RecordDiff(a, b *Record) string {
	switch {
	case a.Kind != b.Kind:
		return "kind"
	case a.Series != b.Series:
		return "series"
	case a.TFirstNs != b.TFirstNs:
		return "t_first_ns"
	case a.TLastNs != b.TLastNs:
		return "t_last_ns"
	case a.EventNs != b.EventNs:
		return "event_ns"
	case !f64Same(a.Value, b.Value):
		return "value"
	case a.Count != b.Count:
		return "count"
	case !f64Same(a.Sum, b.Sum):
		return "sum"
	case !f64Same(a.Min, b.Min):
		return "min"
	case !f64Same(a.Max, b.Max):
		return "max"
	case a.Sketch != b.Sketch:
		return "sketch"
	case a.Verdict != b.Verdict:
		return "verdict"
	}
	return ""
}

// CompareRecords checks two record lists are identical; the error names the first divergence.
func CompareRecords(expected, actual []Record) error {
	for i := 0; i < len(expected) && i < len(actual); i++ {
		if d := RecordDiff(&expected[i], &actual[i]); d != "" {
			return fmt.Errorf("record %d differs in %s: expected %+v, actual %+v", i+1, d, expected[i], actual[i])
		}
	}
	if len(expected) != len(actual) {
		return fmt.Errorf("record count differs: expected %d, actual %d", len(expected), len(actual))
	}
	return nil
}
