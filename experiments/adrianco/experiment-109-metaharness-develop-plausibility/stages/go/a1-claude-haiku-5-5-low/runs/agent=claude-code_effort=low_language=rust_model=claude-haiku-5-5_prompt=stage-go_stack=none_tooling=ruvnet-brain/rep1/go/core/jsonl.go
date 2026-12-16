package core

import (
	"bufio"
	"bytes"
	"encoding/json"
	"fmt"
	"io"
	"math"
	"strconv"
	"strings"
)

// Input line types of the JSON Lines stream (SPEC.md 7.1).
type LineType uint8

const (
	LineTable LineType = iota
	LineSeries
	LineSample
	LineTick
	LineFlush
)

// InputLine is one parsed line of the input stream.
type InputLine struct {
	Type      LineType
	Table     Table
	MaxSeries uint64
	SeriesID  uint64
	Name      string
	Cfg       SeriesConfig
	Sample    Sample
	NowNs     int64
}

// FormatF64 encodes a float as a JSON number, or "NaN", "+Inf", "-Inf" (SPEC.md 7).
func FormatF64(v float64) string {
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

func jsonGet(m map[string]any, k string) (any, error) {
	v, ok := m[k]
	if !ok {
		return nil, fmt.Errorf("missing field %s", k)
	}
	return v, nil
}

func jsonI64(m map[string]any, k string) (int64, error) {
	v, err := jsonGet(m, k)
	if err != nil {
		return 0, err
	}
	n, ok := v.(json.Number)
	if !ok {
		return 0, fmt.Errorf("field %s not a number", k)
	}
	return n.Int64()
}

func jsonU64(m map[string]any, k string) (uint64, error) {
	v, err := jsonGet(m, k)
	if err != nil {
		return 0, err
	}
	switch x := v.(type) {
	case string:
		return strconv.ParseUint(x, 10, 64)
	case json.Number:
		return strconv.ParseUint(x.String(), 10, 64)
	}
	return 0, fmt.Errorf("field %s not u64", k)
}

func jsonStr(m map[string]any, k string) (string, error) {
	v, err := jsonGet(m, k)
	if err != nil {
		return "", err
	}
	s, ok := v.(string)
	if !ok {
		return "", fmt.Errorf("field %s not a string", k)
	}
	return s, nil
}

func jsonF64(m map[string]any, k string) (float64, error) {
	v, err := jsonGet(m, k)
	if err != nil {
		return 0, err
	}
	return f64FromAny(v)
}

func f64FromAny(v any) (float64, error) {
	switch x := v.(type) {
	case json.Number:
		return strconv.ParseFloat(x.String(), 64)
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

func decodeObject(line []byte) (map[string]any, error) {
	dec := json.NewDecoder(bytes.NewReader(line))
	dec.UseNumber()
	var m map[string]any
	if err := dec.Decode(&m); err != nil {
		return nil, err
	}
	if m == nil {
		return nil, fmt.Errorf("line is not an object")
	}
	return m, nil
}

// ParseInputLine parses one line of the input stream.
func ParseInputLine(line []byte) (InputLine, error) {
	m, err := decodeObject(line)
	if err != nil {
		return InputLine{}, err
	}
	typ, err := jsonStr(m, "type")
	if err != nil {
		return InputLine{}, err
	}
	var out InputLine
	switch typ {
	case "table":
		out.Type = LineTable
		t := DefaultTable()
		pa, err := jsonGet(m, "penalties")
		if err != nil {
			return out, err
		}
		arr, ok := pa.([]any)
		if !ok || len(arr) != 12 {
			return out, fmt.Errorf("penalties must have 12 entries")
		}
		for i, p := range arr {
			n, ok := p.(json.Number)
			if !ok {
				return out, fmt.Errorf("penalty")
			}
			x, err := n.Int64()
			if err != nil || x < 0 || x > 255 {
				return out, fmt.Errorf("penalty")
			}
			t.Penalties[i] = uint8(x)
		}
		ver, err := jsonU64(m, "version")
		if err != nil {
			return out, err
		}
		t.Version = uint16(ver)
		if t.WindowNs, err = jsonI64(m, "window_ns"); err != nil {
			return out, err
		}
		gb, err := jsonU64(m, "global_budget")
		if err != nil {
			return out, err
		}
		t.GlobalBudget = uint32(gb)
		sk, err := jsonU64(m, "sample_keep")
		if err != nil {
			return out, err
		}
		t.SampleKeep = uint32(sk)
		if t.MissingFactor, err = jsonI64(m, "missing_factor"); err != nil {
			return out, err
		}
		if t.InfrequentFactor, err = jsonI64(m, "infrequent_factor"); err != nil {
			return out, err
		}
		cm, err := jsonStr(m, "cold_mode")
		if err != nil {
			return out, err
		}
		if cm == "required" {
			t.ColdMode = ColdRequired
		} else {
			t.ColdMode = ColdDisabled
		}
		if t.ColdValidUntilNs, err = jsonI64(m, "cold_valid_until_ns"); err != nil {
			return out, err
		}
		out.Table = t
		if out.MaxSeries, err = jsonU64(m, "max_series"); err != nil {
			return out, err
		}
	case "series":
		out.Type = LineSeries
		var c SeriesConfig
		if out.SeriesID, err = jsonU64(m, "series"); err != nil {
			return out, err
		}
		if out.Name, err = jsonStr(m, "name"); err != nil {
			return out, err
		}
		kn, err := jsonStr(m, "kind")
		if err != nil {
			return out, err
		}
		k, ok := KindFromName(kn)
		if !ok {
			return out, fmt.Errorf("kind %q", kn)
		}
		c.Kind = k
		if c.ExpectedIntervalNs, err = jsonI64(m, "expected_interval_ns"); err != nil {
			return out, err
		}
		if c.Min, err = jsonF64(m, "min"); err != nil {
			return out, err
		}
		if c.Max, err = jsonF64(m, "max"); err != nil {
			return out, err
		}
		if c.MaxStep, err = jsonF64(m, "max_step"); err != nil {
			return out, err
		}
		if c.MaxLagNs, err = jsonI64(m, "max_lag_ns"); err != nil {
			return out, err
		}
		if c.MaxSkewNs, err = jsonI64(m, "max_skew_ns"); err != nil {
			return out, err
		}
		b, err := jsonU64(m, "budget")
		if err != nil {
			return out, err
		}
		c.Budget = uint32(b)
		out.Cfg = c
	case "sample":
		out.Type = LineSample
		s := Sample{}
		if s.Series, err = jsonU64(m, "series"); err != nil {
			return out, err
		}
		if s.EventNs, err = jsonI64(m, "event_ns"); err != nil {
			return out, err
		}
		if s.ArrivalNs, err = jsonI64(m, "arrival_ns"); err != nil {
			return out, err
		}
		if sq, ok := m["seq"]; ok && sq != nil {
			if s.Seq, err = jsonU64(m, "seq"); err != nil {
				return out, err
			}
			s.HasSeq = true
		}
		if s.Value, err = jsonF64(m, "value"); err != nil {
			return out, err
		}
		out.Sample = s
	case "tick":
		out.Type = LineTick
		if out.NowNs, err = jsonI64(m, "now_ns"); err != nil {
			return out, err
		}
	case "flush":
		out.Type = LineFlush
	default:
		return out, fmt.Errorf("unknown line type %s", typ)
	}
	return out, nil
}

// ReadInput parses a whole input stream, skipping blank lines.
func ReadInput(r io.Reader) ([]InputLine, error) {
	var out []InputLine
	sc := bufio.NewScanner(r)
	sc.Buffer(make([]byte, 1<<20), 1<<26)
	n := 0
	for sc.Scan() {
		n++
		line := bytes.TrimSpace(sc.Bytes())
		if len(line) == 0 {
			continue
		}
		l, err := ParseInputLine(line)
		if err != nil {
			return nil, fmt.Errorf("line %d: %w", n, err)
		}
		out = append(out, l)
	}
	return out, sc.Err()
}

// RunStream runs the hot path over parsed input lines and returns every record, in
// emission order. It mirrors plausibility-sim's run_stream.
func RunStream(lines []InputLine) ([]Record, error) {
	var out []Record
	var f *Filter
	sink := func(r *Record) { out = append(out, *r) }
	for i := range lines {
		l := &lines[i]
		switch l.Type {
		case LineTable:
			if f == nil {
				f = NewFilter(l.Table, int(l.MaxSeries))
			} else {
				f.SetTable(l.Table)
			}
		case LineSeries:
			if f == nil {
				return nil, fmt.Errorf("series before table")
			}
			f.Register(l.SeriesID, l.Cfg)
		case LineSample:
			if f == nil {
				return nil, fmt.Errorf("sample before table")
			}
			f.Observe(&l.Sample, sink)
		case LineTick:
			if f == nil {
				return nil, fmt.Errorf("tick before table")
			}
			f.Tick(l.NowNs, sink)
		case LineFlush:
			if f == nil {
				return nil, fmt.Errorf("flush before table")
			}
			f.Flush(sink)
		}
	}
	return out, nil
}

// RecordJSON encodes a record in the output format of SPEC.md 7.2.
func RecordJSON(r *Record) string {
	var b strings.Builder
	v := r.Verdict
	b.WriteString(`{"kind":"`)
	b.WriteString(r.Kind.Name())
	b.WriteString(`","series":"`)
	b.WriteString(strconv.FormatUint(r.Series, 10))
	b.WriteString(`","t_first_ns":`)
	b.WriteString(strconv.FormatInt(r.TFirst, 10))
	b.WriteString(`,"t_last_ns":`)
	b.WriteString(strconv.FormatInt(r.TLast, 10))
	b.WriteString(`,"event_ns":`)
	b.WriteString(strconv.FormatInt(r.EventNs, 10))
	b.WriteString(`,"value":`)
	b.WriteString(FormatF64(r.Value))
	b.WriteString(`,"count":`)
	b.WriteString(strconv.FormatUint(uint64(r.Count), 10))
	b.WriteString(`,"sum":`)
	b.WriteString(FormatF64(r.Sum))
	b.WriteString(`,"min":`)
	b.WriteString(FormatF64(r.Min))
	b.WriteString(`,"max":`)
	b.WriteString(FormatF64(r.Max))
	b.WriteString(`,"sketch":[`)
	for i := 0; i < int(r.Sketch.Len); i++ {
		if i > 0 {
			b.WriteByte(',')
		}
		fmt.Fprintf(&b, "[%d,%d]", r.Sketch.Keys[i], r.Sketch.Counts[i])
	}
	b.WriteString(`],"confidence":`)
	b.WriteString(strconv.Itoa(int(v.Confidence)))
	b.WriteString(`,"action":"`)
	b.WriteString(v.Action.String())
	b.WriteString(`","flags":`)
	b.WriteString(strconv.Itoa(int(v.Flags)))
	b.WriteString(`,"suppressed":`)
	b.WriteString(strconv.FormatUint(uint64(v.Suppressed), 10))
	b.WriteString(`,"lag_ms":`)
	b.WriteString(strconv.FormatUint(uint64(v.LagMs), 10))
	b.WriteString(`,"format_version":`)
	b.WriteString(strconv.Itoa(int(v.FormatVersion)))
	b.WriteString(`,"rung":"`)
	b.WriteString(v.Rung.String())
	b.WriteString(`","threshold_version":`)
	b.WriteString(strconv.Itoa(int(v.ThresholdVersion)))
	b.WriteString("}")
	return b.String()
}

// ParseRecord parses one output record line (SPEC.md 7.2).
func ParseRecord(line []byte) (Record, error) {
	m, err := decodeObject(line)
	if err != nil {
		return Record{}, err
	}
	var r Record
	kn, err := jsonStr(m, "kind")
	if err != nil {
		return r, err
	}
	var ok bool
	if r.Kind, ok = RecordKindFromName(kn); !ok {
		return r, fmt.Errorf("kind %q", kn)
	}
	if r.Series, err = jsonU64(m, "series"); err != nil {
		return r, err
	}
	if r.TFirst, err = jsonI64(m, "t_first_ns"); err != nil {
		return r, err
	}
	if r.TLast, err = jsonI64(m, "t_last_ns"); err != nil {
		return r, err
	}
	if r.EventNs, err = jsonI64(m, "event_ns"); err != nil {
		return r, err
	}
	if r.Value, err = jsonF64(m, "value"); err != nil {
		return r, err
	}
	c, err := jsonU64(m, "count")
	if err != nil {
		return r, err
	}
	r.Count = uint32(c)
	if r.Sum, err = jsonF64(m, "sum"); err != nil {
		return r, err
	}
	if r.Min, err = jsonF64(m, "min"); err != nil {
		return r, err
	}
	if r.Max, err = jsonF64(m, "max"); err != nil {
		return r, err
	}
	sk, err := jsonGet(m, "sketch")
	if err != nil {
		return r, err
	}
	pairs, ok := sk.([]any)
	if !ok {
		return r, fmt.Errorf("sketch")
	}
	if len(pairs) > SketchSlots {
		return r, fmt.Errorf("sketch too long")
	}
	for i, p := range pairs {
		pair, ok := p.([]any)
		if !ok || len(pair) != 2 {
			return r, fmt.Errorf("sketch entry")
		}
		kn, ok1 := pair[0].(json.Number)
		cn, ok2 := pair[1].(json.Number)
		if !ok1 || !ok2 {
			return r, fmt.Errorf("sketch entry")
		}
		k, err := kn.Int64()
		if err != nil {
			return r, err
		}
		cnt, err := cn.Int64()
		if err != nil {
			return r, err
		}
		r.Sketch.Keys[i] = int32(k)
		r.Sketch.Counts[i] = uint32(cnt)
		r.Sketch.Len++
	}
	var v Verdict
	cf, err := jsonU64(m, "confidence")
	if err != nil {
		return r, err
	}
	v.Confidence = uint8(cf)
	an, err := jsonStr(m, "action")
	if err != nil {
		return r, err
	}
	if v.Action, ok = ActionFromName(an); !ok {
		return r, fmt.Errorf("action %q", an)
	}
	fl, err := jsonU64(m, "flags")
	if err != nil {
		return r, err
	}
	v.Flags = uint16(fl)
	sup, err := jsonU64(m, "suppressed")
	if err != nil {
		return r, err
	}
	v.Suppressed = uint32(sup)
	lag, err := jsonU64(m, "lag_ms")
	if err != nil {
		return r, err
	}
	v.LagMs = uint32(lag)
	fv, err := jsonU64(m, "format_version")
	if err != nil {
		return r, err
	}
	v.FormatVersion = uint8(fv)
	rn, err := jsonStr(m, "rung")
	if err != nil {
		return r, err
	}
	if v.Rung, ok = RungFromName(rn); !ok {
		return r, fmt.Errorf("rung %q", rn)
	}
	tv, err := jsonU64(m, "threshold_version")
	if err != nil {
		return r, err
	}
	v.ThresholdVersion = uint16(tv)
	r.Verdict = v
	return r, nil
}

// ReadRecords parses an output file, one record per line.
func ReadRecords(r io.Reader) ([]Record, error) {
	var out []Record
	sc := bufio.NewScanner(r)
	sc.Buffer(make([]byte, 1<<20), 1<<26)
	n := 0
	for sc.Scan() {
		n++
		line := bytes.TrimSpace(sc.Bytes())
		if len(line) == 0 {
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

// f64Same compares by bit pattern, all NaNs equal (ADR 4).
func f64Same(a, b float64) bool {
	return (math.IsNaN(a) && math.IsNaN(b)) || math.Float64bits(a) == math.Float64bits(b)
}

// RecordDiff returns the name of the first field where a and b differ, or "".
func RecordDiff(a, b *Record) string {
	switch {
	case a.Kind != b.Kind:
		return "kind"
	case a.Series != b.Series:
		return "series"
	case a.TFirst != b.TFirst:
		return "t_first_ns"
	case a.TLast != b.TLast:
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

// CompareRecords checks two record lists field by field, in order (SPEC.md 7.3).
func CompareRecords(expected, actual []Record) error {
	n := len(expected)
	if len(actual) < n {
		n = len(actual)
	}
	for i := 0; i < n; i++ {
		if f := RecordDiff(&expected[i], &actual[i]); f != "" {
			return fmt.Errorf("record %d differs in %s:\n  expected %s\n  actual   %s",
				i+1, f, RecordJSON(&expected[i]), RecordJSON(&actual[i]))
		}
	}
	if len(expected) != len(actual) {
		return fmt.Errorf("record count differs: expected %d, actual %d", len(expected), len(actual))
	}
	return nil
}
