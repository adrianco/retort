// Package stream reads and writes the JSON Lines formats of SPEC.md section 7 (ADR 4),
// runs the hot path over an input stream, and compares record streams field by field.
// It mirrors `crates/plausibility-sim/src/jsonl.rs` so that the Rust and Go outputs can
// be compared with the same bytes-independent rules.
package stream

import (
	"bufio"
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"math"
	"strconv"
	"strings"

	plausibility "plausibility/core"
)

// Input is one parsed input line (SPEC.md 7.1).
type Input struct {
	Type string // "table", "series", "sample", "tick" or "flush"

	Table     plausibility.Table // type "table"
	MaxSeries int                // type "table"

	SeriesID   uint64                    // type "series"
	SeriesName string                    // type "series" (ignored by the filter)
	Cfg        plausibility.SeriesConfig // type "series"

	Sample plausibility.Sample // type "sample"
	Now    int64               // type "tick"
}

// ReadInput parses every non-blank line of r.
func ReadInput(r io.Reader) ([]Input, error) {
	var out []Input
	sc := bufio.NewScanner(r)
	sc.Buffer(make([]byte, 1<<20), 1<<26)
	n := 0
	for sc.Scan() {
		n++
		line := sc.Bytes()
		if len(bytes.TrimSpace(line)) == 0 {
			continue
		}
		in, err := ParseInput(line)
		if err != nil {
			return nil, fmt.Errorf("line %d: %w", n, err)
		}
		out = append(out, in)
	}
	if err := sc.Err(); err != nil {
		return nil, err
	}
	return out, nil
}

// ParseInput parses one input line.
func ParseInput(line []byte) (Input, error) {
	m, err := decodeObject(line)
	if err != nil {
		return Input{}, err
	}
	typ, err := getString(m, "type")
	if err != nil {
		return Input{}, err
	}
	switch typ {
	case "table":
		return parseTable(m)
	case "series":
		return parseSeries(m)
	case "sample":
		return parseSample(m)
	case "tick":
		now, err := getI64(m, "now_ns")
		return Input{Type: typ, Now: now}, err
	case "flush":
		return Input{Type: typ}, nil
	default:
		return Input{}, fmt.Errorf("unknown line type %q", typ)
	}
}

func parseTable(m map[string]any) (Input, error) {
	var t plausibility.Table
	var err error
	var v uint64
	if v, err = getU64(m, "version"); err != nil {
		return Input{}, err
	}
	t.Version = uint16(v)
	if t.WindowNs, err = getI64(m, "window_ns"); err != nil {
		return Input{}, err
	}
	if v, err = getU64(m, "global_budget"); err != nil {
		return Input{}, err
	}
	t.GlobalBudget = uint32(v)
	if v, err = getU64(m, "sample_keep"); err != nil {
		return Input{}, err
	}
	t.SampleKeep = uint32(v)
	if t.MissingFactor, err = getI64(m, "missing_factor"); err != nil {
		return Input{}, err
	}
	if t.InfrequentFactor, err = getI64(m, "infrequent_factor"); err != nil {
		return Input{}, err
	}
	cm, err := getString(m, "cold_mode")
	if err != nil {
		return Input{}, err
	}
	switch cm {
	case "required":
		t.ColdMode = plausibility.ColdRequired
	default:
		t.ColdMode = plausibility.ColdDisabled
	}
	if t.ColdValidUntilNs, err = getI64(m, "cold_valid_until_ns"); err != nil {
		return Input{}, err
	}
	pens, err := getArray(m, "penalties")
	if err != nil {
		return Input{}, err
	}
	if len(pens) != 12 {
		return Input{}, errors.New("penalties must have 12 entries")
	}
	for i, p := range pens {
		n, ok := p.(json.Number)
		if !ok {
			return Input{}, errors.New("penalty is not a number")
		}
		x, err := strconv.ParseUint(n.String(), 10, 8)
		if err != nil {
			return Input{}, errors.New("penalty out of range")
		}
		t.Penalties[i] = uint8(x)
	}
	t.DefaultSeries = plausibility.DefaultSeriesConfig()
	maxSeries, err := getU64(m, "max_series")
	if err != nil {
		return Input{}, err
	}
	return Input{Type: "table", Table: t, MaxSeries: int(maxSeries)}, nil
}

func parseSeries(m map[string]any) (Input, error) {
	var cfg plausibility.SeriesConfig
	id, err := getU64(m, "series")
	if err != nil {
		return Input{}, err
	}
	name, err := getString(m, "name")
	if err != nil {
		return Input{}, err
	}
	kind, err := getString(m, "kind")
	if err != nil {
		return Input{}, err
	}
	switch kind {
	case "gauge":
		cfg.Kind = plausibility.KindGauge
	case "counter":
		cfg.Kind = plausibility.KindCounter
	default:
		return Input{}, fmt.Errorf("unknown kind %q", kind)
	}
	if cfg.ExpectedIntervalNs, err = getI64(m, "expected_interval_ns"); err != nil {
		return Input{}, err
	}
	if cfg.Min, err = getF64(m, "min"); err != nil {
		return Input{}, err
	}
	if cfg.Max, err = getF64(m, "max"); err != nil {
		return Input{}, err
	}
	if cfg.MaxStep, err = getF64(m, "max_step"); err != nil {
		return Input{}, err
	}
	if cfg.MaxLagNs, err = getI64(m, "max_lag_ns"); err != nil {
		return Input{}, err
	}
	if cfg.MaxSkewNs, err = getI64(m, "max_skew_ns"); err != nil {
		return Input{}, err
	}
	b, err := getU64(m, "budget")
	if err != nil {
		return Input{}, err
	}
	cfg.Budget = uint32(b)
	return Input{Type: "series", SeriesID: id, SeriesName: name, Cfg: cfg}, nil
}

func parseSample(m map[string]any) (Input, error) {
	var s plausibility.Sample
	var err error
	if s.Series, err = getU64(m, "series"); err != nil {
		return Input{}, err
	}
	if s.EventNs, err = getI64(m, "event_ns"); err != nil {
		return Input{}, err
	}
	if s.ArrivalNs, err = getI64(m, "arrival_ns"); err != nil {
		return Input{}, err
	}
	if seq, ok := m["seq"]; ok && seq != nil {
		if s.Seq, err = getU64(m, "seq"); err != nil {
			return Input{}, err
		}
		s.HasSeq = true
	}
	if s.Value, err = getF64(m, "value"); err != nil {
		return Input{}, err
	}
	return Input{Type: "sample", Sample: s}, nil
}

// Run feeds the input lines through a Filter, as the Rust corpus runner does
// (`run_stream` in jsonl.rs), and returns the records in emission order.
func Run(inputs []Input) ([]plausibility.Record, error) {
	var out []plausibility.Record
	var f *plausibility.Filter
	sink := func(r *plausibility.Record) { out = append(out, *r) }
	for i := range inputs {
		in := &inputs[i]
		switch in.Type {
		case "table":
			if f == nil {
				f = plausibility.NewFilter(in.Table, in.MaxSeries)
			} else {
				f.SetTable(in.Table)
			}
		case "series":
			if f == nil {
				return nil, errors.New("series before table")
			}
			f.Register(in.SeriesID, in.Cfg)
		case "sample":
			if f == nil {
				return nil, errors.New("sample before table")
			}
			f.Observe(&in.Sample, sink)
		case "tick":
			if f == nil {
				return nil, errors.New("tick before table")
			}
			f.Tick(in.Now, sink)
		case "flush":
			if f == nil {
				return nil, errors.New("flush before table")
			}
			f.Flush(sink)
		}
	}
	return out, nil
}

// ---- records -------------------------------------------------------------------------

// ParseRecords parses a JSON Lines record file (the output of the Rust runner).
func ParseRecords(r io.Reader) ([]plausibility.Record, error) {
	var out []plausibility.Record
	sc := bufio.NewScanner(r)
	sc.Buffer(make([]byte, 1<<20), 1<<26)
	n := 0
	for sc.Scan() {
		n++
		line := sc.Bytes()
		if len(bytes.TrimSpace(line)) == 0 {
			continue
		}
		rec, err := ParseRecord(line)
		if err != nil {
			return nil, fmt.Errorf("line %d: %w", n, err)
		}
		out = append(out, rec)
	}
	return out, sc.Err()
}

// ParseRecord parses one record line.
func ParseRecord(line []byte) (plausibility.Record, error) {
	m, err := decodeObject(line)
	if err != nil {
		return plausibility.Record{}, err
	}
	var r plausibility.Record
	kind, err := getString(m, "kind")
	if err != nil {
		return r, err
	}
	switch kind {
	case "sample":
		r.Kind = plausibility.KindSample
	case "run":
		r.Kind = plausibility.KindRun
	case "summary":
		r.Kind = plausibility.KindSummary
	case "missing":
		r.Kind = plausibility.KindMissing
	default:
		return r, fmt.Errorf("unknown kind %q", kind)
	}
	if r.Series, err = getU64(m, "series"); err != nil {
		return r, err
	}
	if r.TFirstNs, err = getI64(m, "t_first_ns"); err != nil {
		return r, err
	}
	if r.TLastNs, err = getI64(m, "t_last_ns"); err != nil {
		return r, err
	}
	if r.EventNs, err = getI64(m, "event_ns"); err != nil {
		return r, err
	}
	if r.Value, err = getF64(m, "value"); err != nil {
		return r, err
	}
	cnt, err := getU64(m, "count")
	if err != nil {
		return r, err
	}
	r.Count = uint32(cnt)
	if r.Sum, err = getF64(m, "sum"); err != nil {
		return r, err
	}
	if r.Min, err = getF64(m, "min"); err != nil {
		return r, err
	}
	if r.Max, err = getF64(m, "max"); err != nil {
		return r, err
	}
	sk, err := getArray(m, "sketch")
	if err != nil {
		return r, err
	}
	if len(sk) > plausibility.SketchSlots {
		return r, errors.New("sketch too long")
	}
	for i, e := range sk {
		pair, ok := e.([]any)
		if !ok || len(pair) != 2 {
			return r, errors.New("bad sketch entry")
		}
		k, err := numberI64(pair[0])
		if err != nil {
			return r, err
		}
		c, err := numberU64(pair[1])
		if err != nil {
			return r, err
		}
		r.Sketch.Keys[i] = int32(k)
		r.Sketch.Counts[i] = uint32(c)
		r.Sketch.Len++
	}
	conf, err := getU64(m, "confidence")
	if err != nil {
		return r, err
	}
	actName, err := getString(m, "action")
	if err != nil {
		return r, err
	}
	act, ok := actionFromName(actName)
	if !ok {
		return r, fmt.Errorf("unknown action %q", actName)
	}
	fl, err := getU64(m, "flags")
	if err != nil {
		return r, err
	}
	sup, err := getU64(m, "suppressed")
	if err != nil {
		return r, err
	}
	lag, err := getU64(m, "lag_ms")
	if err != nil {
		return r, err
	}
	fv, err := getU64(m, "format_version")
	if err != nil {
		return r, err
	}
	rungName, err := getString(m, "rung")
	if err != nil {
		return r, err
	}
	rung, ok := rungFromName(rungName)
	if !ok {
		return r, fmt.Errorf("unknown rung %q", rungName)
	}
	tv, err := getU64(m, "threshold_version")
	if err != nil {
		return r, err
	}
	r.Verdict = plausibility.Verdict{
		Confidence:       uint8(conf),
		Action:           act,
		Flags:            uint16(fl),
		Suppressed:       uint32(sup),
		LagMs:            uint32(lag),
		FormatVersion:    uint8(fv),
		Rung:             rung,
		ThresholdVersion: uint16(tv),
	}
	return r, nil
}

// AppendRecordJSON appends the JSON Lines form of r (SPEC.md 7.2) to dst.
func AppendRecordJSON(dst []byte, r *plausibility.Record) []byte {
	v := r.Verdict
	dst = append(dst, `{"kind":"`...)
	dst = append(dst, r.Kind.String()...)
	dst = append(dst, `","series":"`...)
	dst = strconv.AppendUint(dst, r.Series, 10)
	dst = append(dst, `","t_first_ns":`...)
	dst = strconv.AppendInt(dst, r.TFirstNs, 10)
	dst = append(dst, `,"t_last_ns":`...)
	dst = strconv.AppendInt(dst, r.TLastNs, 10)
	dst = append(dst, `,"event_ns":`...)
	dst = strconv.AppendInt(dst, r.EventNs, 10)
	dst = append(dst, `,"value":`...)
	dst = appendF64(dst, r.Value)
	dst = append(dst, `,"count":`...)
	dst = strconv.AppendUint(dst, uint64(r.Count), 10)
	dst = append(dst, `,"sum":`...)
	dst = appendF64(dst, r.Sum)
	dst = append(dst, `,"min":`...)
	dst = appendF64(dst, r.Min)
	dst = append(dst, `,"max":`...)
	dst = appendF64(dst, r.Max)
	dst = append(dst, `,"sketch":[`...)
	for i := 0; i < int(r.Sketch.Len); i++ {
		if i > 0 {
			dst = append(dst, ',')
		}
		dst = append(dst, '[')
		dst = strconv.AppendInt(dst, int64(r.Sketch.Keys[i]), 10)
		dst = append(dst, ',')
		dst = strconv.AppendUint(dst, uint64(r.Sketch.Counts[i]), 10)
		dst = append(dst, ']')
	}
	dst = append(dst, `],"confidence":`...)
	dst = strconv.AppendUint(dst, uint64(v.Confidence), 10)
	dst = append(dst, `,"action":"`...)
	dst = append(dst, v.Action.String()...)
	dst = append(dst, `","flags":`...)
	dst = strconv.AppendUint(dst, uint64(v.Flags), 10)
	dst = append(dst, `,"suppressed":`...)
	dst = strconv.AppendUint(dst, uint64(v.Suppressed), 10)
	dst = append(dst, `,"lag_ms":`...)
	dst = strconv.AppendUint(dst, uint64(v.LagMs), 10)
	dst = append(dst, `,"format_version":`...)
	dst = strconv.AppendUint(dst, uint64(v.FormatVersion), 10)
	dst = append(dst, `,"rung":"`...)
	dst = append(dst, v.Rung.String()...)
	dst = append(dst, `","threshold_version":`...)
	dst = strconv.AppendUint(dst, uint64(v.ThresholdVersion), 10)
	return append(dst, '}')
}

// WriteRecords writes every record as one JSON line.
func WriteRecords(w io.Writer, rs []plausibility.Record) error {
	bw := bufio.NewWriter(w)
	var buf []byte
	for i := range rs {
		buf = AppendRecordJSON(buf[:0], &rs[i])
		buf = append(buf, '\n')
		if _, err := bw.Write(buf); err != nil {
			return err
		}
	}
	return bw.Flush()
}

func appendF64(dst []byte, v float64) []byte {
	switch {
	case math.IsNaN(v):
		return append(dst, `"NaN"`...)
	case math.IsInf(v, 1):
		return append(dst, `"+Inf"`...)
	case math.IsInf(v, -1):
		return append(dst, `"-Inf"`...)
	default:
		return strconv.AppendFloat(dst, v, 'g', -1, 64)
	}
}

// F64Same is f64 equality by bit pattern, with all NaNs equal (ADR 4).
func F64Same(a, b float64) bool {
	return (math.IsNaN(a) && math.IsNaN(b)) || math.Float64bits(a) == math.Float64bits(b)
}

// RecordDiff returns the name of the first field in which a and b differ, or "".
func RecordDiff(a, b *plausibility.Record) string {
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
	case !F64Same(a.Value, b.Value):
		return "value"
	case a.Count != b.Count:
		return "count"
	case !F64Same(a.Sum, b.Sum):
		return "sum"
	case !F64Same(a.Min, b.Min):
		return "min"
	case !F64Same(a.Max, b.Max):
		return "max"
	case a.Sketch != b.Sketch:
		return "sketch"
	case a.Verdict != b.Verdict:
		return "verdict"
	}
	return ""
}

// CompareRecords checks two record streams field by field. The error describes the
// first divergence.
func CompareRecords(expected, actual []plausibility.Record) error {
	n := len(expected)
	if len(actual) < n {
		n = len(actual)
	}
	for i := 0; i < n; i++ {
		if f := RecordDiff(&expected[i], &actual[i]); f != "" {
			var e, a []byte
			e = AppendRecordJSON(e, &expected[i])
			a = AppendRecordJSON(a, &actual[i])
			return fmt.Errorf("record %d differs in %s:\n  expected %s\n  actual   %s", i+1, f, e, a)
		}
	}
	if len(expected) != len(actual) {
		return fmt.Errorf("record count differs: expected %d, actual %d", len(expected), len(actual))
	}
	return nil
}

// ---- JSON helpers --------------------------------------------------------------------

func decodeObject(line []byte) (map[string]any, error) {
	dec := json.NewDecoder(bytes.NewReader(line))
	dec.UseNumber()
	var v any
	if err := dec.Decode(&v); err != nil {
		return nil, err
	}
	m, ok := v.(map[string]any)
	if !ok {
		return nil, errors.New("line is not a JSON object")
	}
	return m, nil
}

func field(m map[string]any, k string) (any, error) {
	v, ok := m[k]
	if !ok {
		return nil, fmt.Errorf("missing field %s", k)
	}
	return v, nil
}

func getString(m map[string]any, k string) (string, error) {
	v, err := field(m, k)
	if err != nil {
		return "", err
	}
	s, ok := v.(string)
	if !ok {
		return "", fmt.Errorf("field %s is not a string", k)
	}
	return s, nil
}

func getArray(m map[string]any, k string) ([]any, error) {
	v, err := field(m, k)
	if err != nil {
		return nil, err
	}
	a, ok := v.([]any)
	if !ok {
		return nil, fmt.Errorf("field %s is not an array", k)
	}
	return a, nil
}

func numberI64(v any) (int64, error) {
	n, ok := v.(json.Number)
	if !ok {
		return 0, errors.New("expected an integer")
	}
	return strconv.ParseInt(n.String(), 10, 64)
}

func numberU64(v any) (uint64, error) {
	n, ok := v.(json.Number)
	if !ok {
		return 0, errors.New("expected an integer")
	}
	return strconv.ParseUint(n.String(), 10, 64)
}

// getI64 reads a signed integer field.
func getI64(m map[string]any, k string) (int64, error) {
	v, err := field(m, k)
	if err != nil {
		return 0, err
	}
	n, err := numberI64(v)
	if err != nil {
		return 0, fmt.Errorf("field %s: %w", k, err)
	}
	return n, nil
}

// getU64 reads an unsigned integer field, which may be a JSON string (SPEC.md 7).
func getU64(m map[string]any, k string) (uint64, error) {
	v, err := field(m, k)
	if err != nil {
		return 0, err
	}
	switch x := v.(type) {
	case string:
		return strconv.ParseUint(x, 10, 64)
	case json.Number:
		n, err := strconv.ParseUint(x.String(), 10, 64)
		if err != nil {
			return 0, fmt.Errorf("field %s: %w", k, err)
		}
		return n, nil
	}
	return 0, fmt.Errorf("field %s is not an unsigned integer", k)
}

// getF64 reads a float field: a JSON number (rounded to nearest) or "NaN", "+Inf", "-Inf".
func getF64(m map[string]any, k string) (float64, error) {
	v, err := field(m, k)
	if err != nil {
		return 0, err
	}
	switch x := v.(type) {
	case json.Number:
		f, err := strconv.ParseFloat(x.String(), 64)
		if err != nil {
			return 0, fmt.Errorf("field %s: %w", k, err)
		}
		return f, nil
	case string:
		switch strings.TrimSpace(x) {
		case "NaN":
			return math.NaN(), nil
		case "+Inf":
			return math.Inf(1), nil
		case "-Inf":
			return math.Inf(-1), nil
		}
	}
	return 0, fmt.Errorf("field %s is not a float", k)
}

func actionFromName(s string) (plausibility.Action, bool) {
	for a := plausibility.ActionPass; a <= plausibility.ActionSample; a++ {
		if a.String() == s {
			return a, true
		}
	}
	return 0, false
}

func rungFromName(s string) (plausibility.Rung, bool) {
	for r := plausibility.RungPass; r <= plausibility.RungSample; r++ {
		if r.String() == s {
			return r, true
		}
	}
	return 0, false
}
