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

// The JSON Lines input stream and output records (ADR 4, SPEC.md section 7).

// LineType is the type of one input line.
type LineType uint8

const (
	LineTable LineType = iota
	LineSeries
	LineSample
	LineTick
	LineFlush
)

// InputLine is one line of the input stream.
type InputLine struct {
	Type      LineType
	Table     ThresholdTable // LineTable
	MaxSeries uint64         // LineTable
	ID        uint64         // LineSeries
	Name      string         // LineSeries
	Config    SeriesConfig   // LineSeries
	Sample    Sample         // LineSample
	NowNs     int64          // LineTick
}

type obj map[string]json.RawMessage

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

func isIntLiteral(s string) bool {
	if s == "" {
		return false
	}
	return !strings.ContainsAny(s, ".eE")
}

func (m obj) i64(k string) (int64, error) {
	r, err := m.raw(k)
	if err != nil {
		return 0, err
	}
	s := string(bytes.TrimSpace(r))
	if !isIntLiteral(s) {
		return 0, fmt.Errorf("field %s not i64", k)
	}
	v, err := strconv.ParseInt(s, 10, 64)
	if err != nil {
		return 0, fmt.Errorf("field %s not i64", k)
	}
	return v, nil
}

// u64 accepts a JSON integer or a decimal string (series ids, seq).
func (m obj) u64(k string) (uint64, error) {
	r, err := m.raw(k)
	if err != nil {
		return 0, err
	}
	s := string(bytes.TrimSpace(r))
	if strings.HasPrefix(s, "\"") {
		if err := json.Unmarshal(r, &s); err != nil {
			return 0, fmt.Errorf("field %s not u64", k)
		}
	} else if !isIntLiteral(s) {
		return 0, fmt.Errorf("field %s not u64", k)
	}
	v, err := strconv.ParseUint(s, 10, 64)
	if err != nil {
		return 0, fmt.Errorf("field %s not u64", k)
	}
	return v, nil
}

// ParseF64 decodes a JSON float: a number (rounded to nearest) or "NaN", "+Inf", "-Inf".
func ParseF64(r json.RawMessage) (float64, error) {
	s := string(bytes.TrimSpace(r))
	switch s {
	case `"NaN"`:
		return math.NaN(), nil
	case `"+Inf"`:
		return math.Inf(1), nil
	case `"-Inf"`:
		return math.Inf(-1), nil
	}
	if s == "" || s[0] == '"' || s == "null" || s == "true" || s == "false" {
		return 0, fmt.Errorf("bad float %s", s)
	}
	v, err := strconv.ParseFloat(s, 64)
	if err != nil {
		return 0, fmt.Errorf("bad number %s", s)
	}
	return v, nil
}

func (m obj) f64(k string) (float64, error) {
	r, err := m.raw(k)
	if err != nil {
		return 0, err
	}
	return ParseF64(r)
}

// ParseInputLine parses one line of the input stream.
func ParseInputLine(line []byte) (InputLine, error) {
	var m obj
	if err := json.Unmarshal(line, &m); err != nil {
		return InputLine{}, err
	}
	typ, err := m.str("type")
	if err != nil {
		return InputLine{}, err
	}
	var l InputLine
	var e error
	must := func(err error) {
		if err != nil && e == nil {
			e = err
		}
	}
	u := func(k string) uint64 { v, err := m.u64(k); must(err); return v }
	i := func(k string) int64 { v, err := m.i64(k); must(err); return v }
	fl := func(k string) float64 { v, err := m.f64(k); must(err); return v }
	str := func(k string) string { v, err := m.str(k); must(err); return v }
	switch typ {
	case "table":
		l.Type = LineTable
		var pa []json.RawMessage
		r, err := m.raw("penalties")
		if err != nil {
			return l, err
		}
		if err := json.Unmarshal(r, &pa); err != nil {
			return l, fmt.Errorf("penalties")
		}
		if len(pa) != 12 {
			return l, fmt.Errorf("penalties must have 12 entries")
		}
		t := ThresholdTable{DefaultSeries: DefaultGauge()}
		for k, p := range pa {
			v, err := strconv.ParseUint(string(bytes.TrimSpace(p)), 10, 64)
			if err != nil || v > 255 {
				return l, fmt.Errorf("penalty")
			}
			t.Penalties[k] = uint8(v)
		}
		t.Version = uint16(u("version"))
		t.WindowNs = i("window_ns")
		t.GlobalBudget = uint32(u("global_budget"))
		t.SampleKeep = uint32(u("sample_keep"))
		t.MissingFactor = i("missing_factor")
		t.InfrequentFactor = i("infrequent_factor")
		if str("cold_mode") == "required" {
			t.ColdMode = ColdRequired
		}
		t.ColdValidUntilNs = i("cold_valid_until_ns")
		l.Table = t
		l.MaxSeries = u("max_series")
	case "series":
		l.Type = LineSeries
		l.ID = u("series")
		l.Name = str("name")
		k, ok := KindFromName(str("kind"))
		if !ok && e == nil {
			e = fmt.Errorf("kind")
		}
		l.Config = SeriesConfig{
			Kind:               k,
			ExpectedIntervalNs: i("expected_interval_ns"),
			Min:                fl("min"),
			Max:                fl("max"),
			MaxStep:            fl("max_step"),
			MaxLagNs:           i("max_lag_ns"),
			MaxSkewNs:          i("max_skew_ns"),
			Budget:             uint32(u("budget")),
		}
	case "sample":
		l.Type = LineSample
		s := Sample{Series: u("series"), EventNs: i("event_ns"), ArrivalNs: i("arrival_ns"), Value: fl("value")}
		if r, ok := m["seq"]; ok && string(bytes.TrimSpace(r)) != "null" {
			s.HasSeq = true
			s.Seq = u("seq")
		}
		l.Sample = s
	case "tick":
		l.Type = LineTick
		l.NowNs = i("now_ns")
	case "flush":
		l.Type = LineFlush
	default:
		return l, fmt.Errorf("unknown line type %s", typ)
	}
	return l, e
}

// ParseInput parses a whole input stream, skipping blank lines.
func ParseInput(r io.Reader) ([]InputLine, error) {
	var out []InputLine
	sc := bufio.NewScanner(r)
	sc.Buffer(make([]byte, 1<<20), 1<<26)
	n := 0
	for sc.Scan() {
		n++
		b := bytes.TrimSpace(sc.Bytes())
		if len(b) == 0 {
			continue
		}
		l, err := ParseInputLine(b)
		if err != nil {
			return nil, fmt.Errorf("line %d: %w", n, err)
		}
		out = append(out, l)
	}
	return out, sc.Err()
}

// FormatF64 encodes an f64 as Rust's `{:?}` does (shortest round-trip), or the
// strings "NaN", "+Inf", "-Inf", so Go output is byte-identical to Rust output.
func FormatF64(v float64) string {
	switch {
	case math.IsNaN(v):
		return `"NaN"`
	case math.IsInf(v, 1):
		return `"+Inf"`
	case math.IsInf(v, -1):
		return `"-Inf"`
	}
	a := math.Abs(v)
	if a != 0 && (a < 1e-4 || a >= 1e16) {
		// Rust: mantissa digits, "e", exponent without '+' or leading zeros.
		s := strconv.FormatFloat(v, 'e', -1, 64)
		mant, exp, _ := strings.Cut(s, "e")
		x, _ := strconv.Atoi(exp)
		return mant + "e" + strconv.Itoa(x)
	}
	s := strconv.FormatFloat(v, 'f', -1, 64)
	if !strings.Contains(s, ".") {
		s += ".0"
	}
	return s
}

// AppendRecordJSON appends the JSON form of a record (SPEC.md 7.2), without newline.
func AppendRecordJSON(b []byte, r *Record) []byte {
	v := &r.Verdict
	b = append(b, `{"kind":"`...)
	b = append(b, r.Kind.String()...)
	b = append(b, `","series":"`...)
	b = strconv.AppendUint(b, r.Series, 10)
	b = append(b, `","t_first_ns":`...)
	b = strconv.AppendInt(b, r.TFirstNs, 10)
	b = append(b, `,"t_last_ns":`...)
	b = strconv.AppendInt(b, r.TLastNs, 10)
	b = append(b, `,"event_ns":`...)
	b = strconv.AppendInt(b, r.EventNs, 10)
	b = append(b, `,"value":`...)
	b = append(b, FormatF64(r.Value)...)
	b = append(b, `,"count":`...)
	b = strconv.AppendUint(b, uint64(r.Count), 10)
	b = append(b, `,"sum":`...)
	b = append(b, FormatF64(r.Sum)...)
	b = append(b, `,"min":`...)
	b = append(b, FormatF64(r.Min)...)
	b = append(b, `,"max":`...)
	b = append(b, FormatF64(r.Max)...)
	b = append(b, `,"sketch":[`...)
	for i := 0; i < int(r.Sketch.Len); i++ {
		if i > 0 {
			b = append(b, ',')
		}
		b = append(b, '[')
		b = strconv.AppendInt(b, int64(r.Sketch.Keys[i]), 10)
		b = append(b, ',')
		b = strconv.AppendUint(b, uint64(r.Sketch.Counts[i]), 10)
		b = append(b, ']')
	}
	b = append(b, `],"confidence":`...)
	b = strconv.AppendUint(b, uint64(v.Confidence), 10)
	b = append(b, `,"action":"`...)
	b = append(b, v.Action.String()...)
	b = append(b, `","flags":`...)
	b = strconv.AppendUint(b, uint64(v.Flags), 10)
	b = append(b, `,"suppressed":`...)
	b = strconv.AppendUint(b, uint64(v.Suppressed), 10)
	b = append(b, `,"lag_ms":`...)
	b = strconv.AppendUint(b, uint64(v.LagMs), 10)
	b = append(b, `,"format_version":`...)
	b = strconv.AppendUint(b, uint64(v.FormatVersion), 10)
	b = append(b, `,"rung":"`...)
	b = append(b, v.Rung.String()...)
	b = append(b, `","threshold_version":`...)
	b = strconv.AppendUint(b, uint64(v.ThresholdVersion), 10)
	b = append(b, '}')
	return b
}

// RecordsText renders records as JSON Lines.
func RecordsText(rs []Record) []byte {
	var b []byte
	for i := range rs {
		b = AppendRecordJSON(b, &rs[i])
		b = append(b, '\n')
	}
	return b
}

// ParseRecord parses one output record.
func ParseRecord(line []byte) (Record, error) {
	var m obj
	if err := json.Unmarshal(line, &m); err != nil {
		return Record{}, err
	}
	var e error
	must := func(err error) {
		if err != nil && e == nil {
			e = err
		}
	}
	u := func(k string) uint64 { v, err := m.u64(k); must(err); return v }
	i := func(k string) int64 { v, err := m.i64(k); must(err); return v }
	fl := func(k string) float64 { v, err := m.f64(k); must(err); return v }
	str := func(k string) string { v, err := m.str(k); must(err); return v }

	var r Record
	var sk [][2]json.Number
	raw, err := m.raw("sketch")
	if err != nil {
		return r, err
	}
	if err := json.Unmarshal(raw, &sk); err != nil || len(sk) > SketchSlots {
		return r, fmt.Errorf("bad sketch")
	}
	for k, p := range sk {
		key, err1 := strconv.ParseInt(string(p[0]), 10, 32)
		cnt, err2 := strconv.ParseUint(string(p[1]), 10, 32)
		if err1 != nil || err2 != nil {
			return r, fmt.Errorf("bad sketch entry")
		}
		r.Sketch.Keys[k] = int32(key)
		r.Sketch.Counts[k] = uint32(cnt)
		r.Sketch.Len++
	}
	kind, ok := RecordKindFromName(str("kind"))
	if !ok && e == nil {
		e = fmt.Errorf("kind")
	}
	act, ok := ActionFromName(str("action"))
	if !ok && e == nil {
		e = fmt.Errorf("action")
	}
	rung, ok := RungFromName(str("rung"))
	if !ok && e == nil {
		e = fmt.Errorf("rung")
	}
	r.Kind = kind
	r.Series = u("series")
	r.TFirstNs = i("t_first_ns")
	r.TLastNs = i("t_last_ns")
	r.EventNs = i("event_ns")
	r.Value = fl("value")
	r.Count = uint32(u("count"))
	r.Sum = fl("sum")
	r.Min = fl("min")
	r.Max = fl("max")
	r.Verdict = Verdict{
		Confidence:       uint8(u("confidence")),
		Action:           act,
		Flags:            uint16(u("flags")),
		Suppressed:       uint32(u("suppressed")),
		LagMs:            uint32(u("lag_ms")),
		FormatVersion:    uint8(u("format_version")),
		Rung:             rung,
		ThresholdVersion: uint16(u("threshold_version")),
	}
	return r, e
}

// ParseRecords parses a JSON Lines record stream, skipping blank lines.
func ParseRecords(r io.Reader) ([]Record, error) {
	var out []Record
	sc := bufio.NewScanner(r)
	sc.Buffer(make([]byte, 1<<20), 1<<26)
	n := 0
	for sc.Scan() {
		n++
		b := bytes.TrimSpace(sc.Bytes())
		if len(b) == 0 {
			continue
		}
		rec, err := ParseRecord(b)
		if err != nil {
			return nil, fmt.Errorf("line %d: %w", n, err)
		}
		out = append(out, rec)
	}
	return out, sc.Err()
}

// F64Same compares by bit pattern with all NaNs equal (ADR 4).
func F64Same(a, b float64) bool {
	return (math.IsNaN(a) && math.IsNaN(b)) || math.Float64bits(a) == math.Float64bits(b)
}

// RecordDiff returns the name of the first differing field, or "" if equal.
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

// CompareRecords compares two record lists field by field; the error describes the
// first divergence.
func CompareRecords(expected, actual []Record) error {
	n := len(expected)
	if len(actual) < n {
		n = len(actual)
	}
	for i := 0; i < n; i++ {
		if d := RecordDiff(&expected[i], &actual[i]); d != "" {
			return fmt.Errorf("record %d differs in %s:\n  expected %s\n  actual   %s",
				i+1, d, AppendRecordJSON(nil, &expected[i]), AppendRecordJSON(nil, &actual[i]))
		}
	}
	if len(expected) != len(actual) {
		return fmt.Errorf("record count differs: expected %d, actual %d", len(expected), len(actual))
	}
	return nil
}

// RunStream runs the hot path over an input stream (the corpus runner, SPEC.md 7.3).
func RunStream(lines []InputLine) ([]Record, error) {
	var out []Record
	var f *Filter
	sink := SinkFunc(func(r *Record) { out = append(out, *r) })
	for k := range lines {
		l := &lines[k]
		if l.Type != LineTable && f == nil {
			return nil, fmt.Errorf("line %d before table", k+1)
		}
		switch l.Type {
		case LineTable:
			if f == nil {
				f = NewFilter(l.Table, int(min(l.MaxSeries, math.MaxUint32)))
			} else {
				f.SetTable(l.Table)
			}
		case LineSeries:
			f.Register(l.ID, l.Config)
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

// InputLineJSON renders an input line in the stream format (SPEC.md 7.1).
func InputLineJSON(l *InputLine) string {
	switch l.Type {
	case LineTable:
		t := &l.Table
		mode := "disabled"
		if t.ColdMode == ColdRequired {
			mode = "required"
		}
		p := make([]string, 12)
		for i, x := range t.Penalties {
			p[i] = strconv.Itoa(int(x))
		}
		return fmt.Sprintf(`{"type":"table","version":%d,"window_ns":%d,"global_budget":%d,"sample_keep":%d,"missing_factor":%d,"infrequent_factor":%d,"cold_mode":"%s","cold_valid_until_ns":%d,"penalties":[%s],"max_series":%d}`,
			t.Version, t.WindowNs, t.GlobalBudget, t.SampleKeep, t.MissingFactor, t.InfrequentFactor, mode, t.ColdValidUntilNs, strings.Join(p, ","), l.MaxSeries)
	case LineSeries:
		c := &l.Config
		return fmt.Sprintf(`{"type":"series","series":"%d","name":%q,"kind":"%s","expected_interval_ns":%d,"min":%s,"max":%s,"max_step":%s,"max_lag_ns":%d,"max_skew_ns":%d,"budget":%d}`,
			l.ID, l.Name, c.Kind, c.ExpectedIntervalNs, FormatF64(c.Min), FormatF64(c.Max), FormatF64(c.MaxStep), c.MaxLagNs, c.MaxSkewNs, c.Budget)
	case LineSample:
		s := &l.Sample
		seq := "null"
		if s.HasSeq {
			seq = `"` + strconv.FormatUint(s.Seq, 10) + `"`
		}
		return fmt.Sprintf(`{"type":"sample","series":"%d","event_ns":%d,"arrival_ns":%d,"seq":%s,"value":%s}`,
			s.Series, s.EventNs, s.ArrivalNs, seq, FormatF64(s.Value))
	case LineTick:
		return fmt.Sprintf(`{"type":"tick","now_ns":%d}`, l.NowNs)
	default:
		return `{"type":"flush"}`
	}
}
