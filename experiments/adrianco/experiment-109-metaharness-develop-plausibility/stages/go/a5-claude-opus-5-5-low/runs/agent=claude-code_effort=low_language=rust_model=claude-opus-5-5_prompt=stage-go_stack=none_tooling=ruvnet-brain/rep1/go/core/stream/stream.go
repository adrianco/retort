// Package stream reads and writes the JSON Lines corpus format (SPEC.md section 7)
// and runs the Go hot path over an input stream. Standard library only.
package stream

import (
	"bufio"
	"bytes"
	"encoding/json"
	"fmt"
	"io"
	"math"
	"strconv"
	"strings"

	"plausibility/core"
)

// LineType of an input line.
type LineType uint8

const (
	LineTable LineType = iota
	LineSeries
	LineSample
	LineTick
	LineFlush
)

// InputLine is one parsed input line.
type InputLine struct {
	Type      LineType
	Table     core.ThresholdTable
	MaxSeries uint64
	ID        uint64
	Name      string
	Cfg       core.SeriesConfig
	Sample    core.Sample
	NowNs     int64
}

type obj map[string]json.RawMessage

func decode(line []byte) (obj, error) {
	var m obj
	d := json.NewDecoder(bytes.NewReader(line))
	d.UseNumber()
	if err := d.Decode(&m); err != nil {
		return nil, err
	}
	return m, nil
}

func (m obj) raw(k string) (json.RawMessage, error) {
	v, ok := m[k]
	if !ok {
		return nil, fmt.Errorf("missing field %s", k)
	}
	return v, nil
}

func (m obj) str(k string) (string, error) {
	r, err := m.raw(k)
	if err != nil {
		return "", err
	}
	var s string
	if err := json.Unmarshal(r, &s); err != nil {
		return "", fmt.Errorf("field %s not a string", k)
	}
	return s, nil
}

func (m obj) i64(k string) (int64, error) {
	r, err := m.raw(k)
	if err != nil {
		return 0, err
	}
	v, err := strconv.ParseInt(string(r), 10, 64)
	if err != nil {
		return 0, fmt.Errorf("field %s not i64", k)
	}
	return v, nil
}

// u64 accepts a JSON integer or a decimal string.
func (m obj) u64(k string) (uint64, error) {
	r, err := m.raw(k)
	if err != nil {
		return 0, err
	}
	s := string(r)
	if strings.HasPrefix(s, "\"") {
		if err := json.Unmarshal(r, &s); err != nil {
			return 0, err
		}
	}
	v, err := strconv.ParseUint(s, 10, 64)
	if err != nil {
		return 0, fmt.Errorf("field %s not u64", k)
	}
	return v, nil
}

// ParseF64 decodes a JSON number (rounded to nearest) or "NaN", "+Inf", "-Inf".
func ParseF64(r json.RawMessage) (float64, error) {
	s := string(r)
	switch s {
	case `"NaN"`:
		return math.NaN(), nil
	case `"+Inf"`:
		return math.Inf(1), nil
	case `"-Inf"`:
		return math.Inf(-1), nil
	}
	if strings.HasPrefix(s, "\"") {
		return 0, fmt.Errorf("bad float string %s", s)
	}
	return strconv.ParseFloat(s, 64)
}

func (m obj) f64(k string) (float64, error) {
	r, err := m.raw(k)
	if err != nil {
		return 0, err
	}
	v, err := ParseF64(r)
	if err != nil {
		return 0, fmt.Errorf("field %s: %v", k, err)
	}
	return v, nil
}

// errs collects the first error of a sequence of field reads.
type errs struct{ err error }

func (e *errs) i64(m obj, k string) int64 {
	v, err := m.i64(k)
	if e.err == nil {
		e.err = err
	}
	return v
}
func (e *errs) u64(m obj, k string) uint64 {
	v, err := m.u64(k)
	if e.err == nil {
		e.err = err
	}
	return v
}
func (e *errs) f64(m obj, k string) float64 {
	v, err := m.f64(k)
	if e.err == nil {
		e.err = err
	}
	return v
}
func (e *errs) str(m obj, k string) string {
	v, err := m.str(k)
	if e.err == nil {
		e.err = err
	}
	return v
}

// ParseInput parses one input line.
func ParseInput(line []byte) (InputLine, error) {
	m, err := decode(line)
	if err != nil {
		return InputLine{}, err
	}
	var e errs
	var l InputLine
	switch t := e.str(m, "type"); t {
	case "table":
		l.Type = LineTable
		tb := core.DefaultTable()
		var pens []uint64
		pr, err := m.raw("penalties")
		if err != nil {
			return l, err
		}
		if err := json.Unmarshal(pr, &pens); err != nil || len(pens) != 12 {
			return l, fmt.Errorf("penalties must have 12 entries")
		}
		for i, p := range pens {
			if p > 255 {
				return l, fmt.Errorf("penalty")
			}
			tb.Penalties[i] = uint8(p)
		}
		tb.Version = uint16(e.u64(m, "version"))
		tb.WindowNs = e.i64(m, "window_ns")
		tb.GlobalBudget = uint32(e.u64(m, "global_budget"))
		tb.SampleKeep = uint32(e.u64(m, "sample_keep"))
		tb.MissingFactor = e.i64(m, "missing_factor")
		tb.InfrequentFactor = e.i64(m, "infrequent_factor")
		if e.str(m, "cold_mode") == "required" {
			tb.ColdMode = core.ColdRequired
		}
		tb.ColdValidUntilNs = e.i64(m, "cold_valid_until_ns")
		l.Table = tb
		l.MaxSeries = e.u64(m, "max_series")
	case "series":
		l.Type = LineSeries
		l.ID = e.u64(m, "series")
		l.Name = e.str(m, "name")
		k, ok := core.ParseKind(e.str(m, "kind"))
		if !ok && e.err == nil {
			e.err = fmt.Errorf("kind")
		}
		l.Cfg = core.SeriesConfig{Kind: k, ExpectedIntervalNs: e.i64(m, "expected_interval_ns"),
			Min: e.f64(m, "min"), Max: e.f64(m, "max"), MaxStep: e.f64(m, "max_step"),
			MaxLagNs: e.i64(m, "max_lag_ns"), MaxSkewNs: e.i64(m, "max_skew_ns"), Budget: uint32(e.u64(m, "budget"))}
	case "sample":
		l.Type = LineSample
		l.Sample = core.Sample{Series: e.u64(m, "series"), EventNs: e.i64(m, "event_ns"),
			ArrivalNs: e.i64(m, "arrival_ns"), Value: e.f64(m, "value")}
		if r, ok := m["seq"]; ok && string(r) != "null" {
			l.Sample.HasSeq = true
			l.Sample.Seq = e.u64(m, "seq")
		}
	case "tick":
		l.Type = LineTick
		l.NowNs = e.i64(m, "now_ns")
	case "flush":
		l.Type = LineFlush
	default:
		if e.err == nil {
			e.err = fmt.Errorf("unknown line type %s", t)
		}
	}
	return l, e.err
}

// ParseRecord parses one output record line.
func ParseRecord(line []byte) (core.Record, error) {
	m, err := decode(line)
	if err != nil {
		return core.Record{}, err
	}
	var e errs
	var r core.Record
	var ok bool
	if r.Kind, ok = core.ParseRecordKind(e.str(m, "kind")); !ok && e.err == nil {
		e.err = fmt.Errorf("kind")
	}
	r.Series = e.u64(m, "series")
	r.TFirstNs = e.i64(m, "t_first_ns")
	r.TLastNs = e.i64(m, "t_last_ns")
	r.EventNs = e.i64(m, "event_ns")
	r.Value = e.f64(m, "value")
	r.Count = uint32(e.u64(m, "count"))
	r.Sum = e.f64(m, "sum")
	r.Min = e.f64(m, "min")
	r.Max = e.f64(m, "max")
	var sk [][2]int64
	if sr, err := m.raw("sketch"); err != nil {
		return r, err
	} else if err := json.Unmarshal(sr, &sk); err != nil || len(sk) > core.SketchSlots {
		return r, fmt.Errorf("bad sketch")
	}
	for i, p := range sk {
		r.Sketch.Keys[i] = int32(p[0])
		r.Sketch.Counts[i] = uint32(p[1])
		r.Sketch.Len++
	}
	v := &r.Verdict
	v.Confidence = uint8(e.u64(m, "confidence"))
	if v.Action, ok = core.ParseAction(e.str(m, "action")); !ok && e.err == nil {
		e.err = fmt.Errorf("action")
	}
	v.Flags = uint16(e.u64(m, "flags"))
	v.Suppressed = uint32(e.u64(m, "suppressed"))
	v.LagMs = uint32(e.u64(m, "lag_ms"))
	v.FormatVersion = uint8(e.u64(m, "format_version"))
	if v.Rung, ok = core.ParseRung(e.str(m, "rung")); !ok && e.err == nil {
		e.err = fmt.Errorf("rung")
	}
	v.ThresholdVersion = uint16(e.u64(m, "threshold_version"))
	return r, e.err
}

// F64JSON encodes a float: shortest round-trip number, or "NaN", "+Inf", "-Inf".
func F64JSON(v float64) string {
	switch {
	case math.IsNaN(v):
		return `"NaN"`
	case math.IsInf(v, 1):
		return `"+Inf"`
	case math.IsInf(v, -1):
		return `"-Inf"`
	}
	s := strconv.FormatFloat(v, 'g', -1, 64)
	if !strings.ContainsAny(s, ".eEn") {
		s += ".0"
	}
	return s
}

// RecordJSON encodes a record as one JSON line (no newline).
func RecordJSON(r *core.Record) string {
	var b strings.Builder
	v := &r.Verdict
	fmt.Fprintf(&b, `{"kind":"%s","series":"%d","t_first_ns":%d,"t_last_ns":%d,"event_ns":%d,"value":%s,"count":%d,"sum":%s,"min":%s,"max":%s,"sketch":[`,
		r.Kind, r.Series, r.TFirstNs, r.TLastNs, r.EventNs, F64JSON(r.Value), r.Count, F64JSON(r.Sum), F64JSON(r.Min), F64JSON(r.Max))
	for i := 0; i < int(r.Sketch.Len); i++ {
		if i > 0 {
			b.WriteByte(',')
		}
		fmt.Fprintf(&b, "[%d,%d]", r.Sketch.Keys[i], r.Sketch.Counts[i])
	}
	fmt.Fprintf(&b, `],"confidence":%d,"action":"%s","flags":%d,"suppressed":%d,"lag_ms":%d,"format_version":%d,"rung":"%s","threshold_version":%d}`,
		v.Confidence, v.Action, v.Flags, v.Suppressed, v.LagMs, v.FormatVersion, v.Rung, v.ThresholdVersion)
	return b.String()
}

func sameF64(a, b float64) bool {
	return (math.IsNaN(a) && math.IsNaN(b)) || math.Float64bits(a) == math.Float64bits(b)
}

// RecordDiff returns the name of the first differing field, or "" (SPEC.md 7.3).
func RecordDiff(a, b *core.Record) string {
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
	case !sameF64(a.Value, b.Value):
		return "value"
	case a.Count != b.Count:
		return "count"
	case !sameF64(a.Sum, b.Sum):
		return "sum"
	case !sameF64(a.Min, b.Min):
		return "min"
	case !sameF64(a.Max, b.Max):
		return "max"
	case a.Sketch != b.Sketch:
		return "sketch"
	case a.Verdict != b.Verdict:
		return "verdict"
	}
	return ""
}

// Compare compares two record lists field by field.
func Compare(expected, actual []core.Record) error {
	n := len(expected)
	if len(actual) < n {
		n = len(actual)
	}
	for i := 0; i < n; i++ {
		if d := RecordDiff(&expected[i], &actual[i]); d != "" {
			return fmt.Errorf("record %d differs in %s:\n  expected %s\n  actual   %s", i+1, d,
				RecordJSON(&expected[i]), RecordJSON(&actual[i]))
		}
	}
	if len(expected) != len(actual) {
		return fmt.Errorf("record count differs: expected %d, actual %d", len(expected), len(actual))
	}
	return nil
}

func eachLine(r io.Reader, fn func(n int, line []byte) error) error {
	sc := bufio.NewScanner(r)
	sc.Buffer(make([]byte, 1<<20), 1<<24)
	n := 0
	for sc.Scan() {
		n++
		line := bytes.TrimSpace(sc.Bytes())
		if len(line) == 0 {
			continue
		}
		if err := fn(n, line); err != nil {
			return fmt.Errorf("line %d: %w", n, err)
		}
	}
	return sc.Err()
}

// ReadInput parses a whole input stream.
func ReadInput(r io.Reader) ([]InputLine, error) {
	var out []InputLine
	err := eachLine(r, func(_ int, l []byte) error {
		x, err := ParseInput(l)
		out = append(out, x)
		return err
	})
	return out, err
}

// ReadRecords parses a whole record stream.
func ReadRecords(r io.Reader) ([]core.Record, error) {
	var out []core.Record
	err := eachLine(r, func(_ int, l []byte) error {
		x, err := ParseRecord(l)
		out = append(out, x)
		return err
	})
	return out, err
}

// Run runs the Go hot path over an input stream (the corpus runner).
func Run(lines []InputLine) ([]core.Record, error) {
	var out []core.Record
	var f *core.Filter
	sink := core.SinkFunc(func(r *core.Record) { out = append(out, *r) })
	for i := range lines {
		l := &lines[i]
		if f == nil && l.Type != LineTable {
			return nil, fmt.Errorf("line %d before table", i+1)
		}
		switch l.Type {
		case LineTable:
			if f == nil {
				f = core.NewFilter(l.Table, int(l.MaxSeries))
			} else {
				f.SetTable(l.Table)
			}
		case LineSeries:
			f.Register(l.ID, l.Cfg)
		case LineSample:
			f.Observe(&l.Sample, sink)
		case LineTick:
			f.Tick(l.NowNs, sink)
		case LineFlush:
			f.Flush(sink)
		}
	}
	return out, nil
}
