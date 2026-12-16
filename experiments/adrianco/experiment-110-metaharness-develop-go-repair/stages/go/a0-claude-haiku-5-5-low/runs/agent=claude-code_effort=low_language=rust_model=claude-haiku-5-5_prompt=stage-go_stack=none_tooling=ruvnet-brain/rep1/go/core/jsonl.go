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

// The JSON Lines stream (ADR 4, SPEC.md section 7): the input the hot path reads and
// the output records it writes. Series ids and seq are decimal strings; floats are
// JSON numbers or "NaN", "+Inf", "-Inf".

// InputKind is the type of an input line.
type InputKind uint8

const (
	InTable InputKind = iota
	InSeries
	InSample
	InTick
	InFlush
)

// InputLine is one parsed input line.
type InputLine struct {
	Kind      InputKind
	Table     ThresholdTable // InTable
	MaxSeries int            // InTable
	ID        uint64         // InSeries
	Name      string         // InSeries
	Config    SeriesConfig   // InSeries
	Sample    Sample         // InSample
	NowNs     int64          // InTick
}

// FormatFloat encodes a float as the stream does: shortest round-trip, or a string
// for NaN and the infinities.
func FormatFloat(v float64) string {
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

// ParseFloat reads a stream float: a JSON number, or one of the three strings.
func ParseFloat(s string) (float64, error) {
	switch s {
	case "NaN":
		return math.NaN(), nil
	case "+Inf":
		return math.Inf(1), nil
	case "-Inf":
		return math.Inf(-1), nil
	}
	return strconv.ParseFloat(s, 64)
}

// ParseInputLine parses one line of the input stream (SPEC.md 7.1).
func ParseInputLine(line []byte) (InputLine, error) {
	m, err := decodeObject(line)
	if err != nil {
		return InputLine{}, err
	}
	typ, err := m.str("type")
	if err != nil {
		return InputLine{}, err
	}
	switch typ {
	case "table":
		var l InputLine
		l.Kind = InTable
		l.Table = DefaultTable()
		pens, err := m.raw("penalties")
		if err != nil {
			return l, err
		}
		var pa []json.Number
		if err := json.Unmarshal(pens, &pa); err != nil || len(pa) != 12 {
			return l, fmt.Errorf("penalties must have 12 entries")
		}
		for i, p := range pa {
			x, err := strconv.ParseUint(p.String(), 10, 8)
			if err != nil {
				return l, fmt.Errorf("penalty: %v", err)
			}
			l.Table.Penalties[i] = uint8(x)
		}
		if l.Table.Version, err = m.u16("version"); err != nil {
			return l, err
		}
		if l.Table.WindowNs, err = m.i64("window_ns"); err != nil {
			return l, err
		}
		if l.Table.GlobalBudget, err = m.u32("global_budget"); err != nil {
			return l, err
		}
		if l.Table.SampleKeep, err = m.u32("sample_keep"); err != nil {
			return l, err
		}
		if l.Table.MissingFactor, err = m.i64("missing_factor"); err != nil {
			return l, err
		}
		if l.Table.InfrequentFactor, err = m.i64("infrequent_factor"); err != nil {
			return l, err
		}
		cm, err := m.str("cold_mode")
		if err != nil {
			return l, err
		}
		if cm == "required" {
			l.Table.ColdMode = ColdRequired
		}
		if l.Table.ColdValidUntilNs, err = m.i64("cold_valid_until_ns"); err != nil {
			return l, err
		}
		ms, err := m.u64("max_series")
		if err != nil {
			return l, err
		}
		l.MaxSeries = int(ms)
		return l, nil
	case "series":
		var l InputLine
		l.Kind = InSeries
		if l.ID, err = m.u64("series"); err != nil {
			return l, err
		}
		if l.Name, err = m.str("name"); err != nil {
			return l, err
		}
		kn, err := m.str("kind")
		if err != nil {
			return l, err
		}
		k, ok := ParseKind(kn)
		if !ok {
			return l, fmt.Errorf("unknown kind %q", kn)
		}
		l.Config.Kind = k
		if l.Config.ExpectedIntervalNs, err = m.i64("expected_interval_ns"); err != nil {
			return l, err
		}
		if l.Config.Min, err = m.f64("min"); err != nil {
			return l, err
		}
		if l.Config.Max, err = m.f64("max"); err != nil {
			return l, err
		}
		if l.Config.MaxStep, err = m.f64("max_step"); err != nil {
			return l, err
		}
		if l.Config.MaxLagNs, err = m.i64("max_lag_ns"); err != nil {
			return l, err
		}
		if l.Config.MaxSkewNs, err = m.i64("max_skew_ns"); err != nil {
			return l, err
		}
		if l.Config.Budget, err = m.u32("budget"); err != nil {
			return l, err
		}
		return l, nil
	case "sample":
		var l InputLine
		l.Kind = InSample
		s := &l.Sample
		if s.Series, err = m.u64("series"); err != nil {
			return l, err
		}
		if s.EventNs, err = m.i64("event_ns"); err != nil {
			return l, err
		}
		if s.ArrivalNs, err = m.i64("arrival_ns"); err != nil {
			return l, err
		}
		if s.Value, err = m.f64("value"); err != nil {
			return l, err
		}
		if raw, ok := m["seq"]; ok && !bytes.Equal(bytes.TrimSpace(raw), []byte("null")) {
			if s.Seq, err = m.u64("seq"); err != nil {
				return l, err
			}
			s.HasSeq = true
		}
		return l, nil
	case "tick":
		var l InputLine
		l.Kind = InTick
		if l.NowNs, err = m.i64("now_ns"); err != nil {
			return l, err
		}
		return l, nil
	case "flush":
		return InputLine{Kind: InFlush}, nil
	}
	return InputLine{}, fmt.Errorf("unknown line type %q", typ)
}

// Replay runs a stream through a filter, passing every output record to emit. The
// first line must be a table line.
func Replay(lines []InputLine, emit Emit) error {
	var f *Filter
	for i := range lines {
		l := &lines[i]
		if l.Kind == InTable {
			if f == nil {
				f = NewFilter(l.Table, l.MaxSeries)
			} else {
				f.SetTable(l.Table)
			}
			continue
		}
		if f == nil {
			return fmt.Errorf("%s line before table", kindName(l.Kind))
		}
		switch l.Kind {
		case InSeries:
			f.Register(l.ID, l.Config)
		case InSample:
			f.Observe(l.Sample, emit)
		case InTick:
			f.Tick(l.NowNs, emit)
		case InFlush:
			f.Flush(emit)
		}
	}
	return nil
}

func kindName(k InputKind) string {
	return [...]string{"table", "series", "sample", "tick", "flush"}[k]
}

// ParseInput reads a whole input stream, skipping blank lines.
func ParseInput(r io.Reader) ([]InputLine, error) {
	var out []InputLine
	sc := bufio.NewScanner(r)
	sc.Buffer(make([]byte, 1<<20), 1<<30)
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

// AppendRecordJSON appends the stream encoding of r (SPEC.md 7.2), with the same field
// order as the Rust reference.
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
	b = append(b, FormatFloat(r.Value)...)
	b = append(b, `,"count":`...)
	b = strconv.AppendUint(b, uint64(r.Count), 10)
	b = append(b, `,"sum":`...)
	b = append(b, FormatFloat(r.Sum)...)
	b = append(b, `,"min":`...)
	b = append(b, FormatFloat(r.Min)...)
	b = append(b, `,"max":`...)
	b = append(b, FormatFloat(r.Max)...)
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

// RecordJSON is AppendRecordJSON as a string.
func RecordJSON(r *Record) string { return string(AppendRecordJSON(nil, r)) }

// ParseRecord reads one output record line (SPEC.md 7.2).
func ParseRecord(line []byte) (Record, error) {
	m, err := decodeObject(line)
	if err != nil {
		return Record{}, err
	}
	var r Record
	kn, err := m.str("kind")
	if err != nil {
		return r, err
	}
	rk, ok := ParseRecordKind(kn)
	if !ok {
		return r, fmt.Errorf("unknown kind %q", kn)
	}
	r.Kind = rk
	if r.Series, err = m.u64("series"); err != nil {
		return r, err
	}
	if r.TFirstNs, err = m.i64("t_first_ns"); err != nil {
		return r, err
	}
	if r.TLastNs, err = m.i64("t_last_ns"); err != nil {
		return r, err
	}
	if r.EventNs, err = m.i64("event_ns"); err != nil {
		return r, err
	}
	if r.Value, err = m.f64("value"); err != nil {
		return r, err
	}
	if r.Count, err = m.u32("count"); err != nil {
		return r, err
	}
	if r.Sum, err = m.f64("sum"); err != nil {
		return r, err
	}
	if r.Min, err = m.f64("min"); err != nil {
		return r, err
	}
	if r.Max, err = m.f64("max"); err != nil {
		return r, err
	}
	raw, err := m.raw("sketch")
	if err != nil {
		return r, err
	}
	var entries [][2]json.Number
	if err := json.Unmarshal(raw, &entries); err != nil {
		return r, fmt.Errorf("sketch: %w", err)
	}
	if len(entries) > SketchSlots {
		return r, fmt.Errorf("sketch has %d entries", len(entries))
	}
	for i, e := range entries {
		k, err := strconv.ParseInt(e[0].String(), 10, 32)
		if err != nil {
			return r, fmt.Errorf("sketch key: %w", err)
		}
		c, err := strconv.ParseUint(e[1].String(), 10, 32)
		if err != nil {
			return r, fmt.Errorf("sketch count: %w", err)
		}
		r.Sketch.Keys[i] = int32(k)
		r.Sketch.Counts[i] = uint32(c)
	}
	r.Sketch.Len = uint8(len(entries))
	if r.Verdict.Confidence, err = m.u8("confidence"); err != nil {
		return r, err
	}
	an, err := m.str("action")
	if err != nil {
		return r, err
	}
	a, ok := ParseAction(an)
	if !ok {
		return r, fmt.Errorf("unknown action %q", an)
	}
	r.Verdict.Action = a
	if r.Verdict.Flags, err = m.u16("flags"); err != nil {
		return r, err
	}
	if r.Verdict.Suppressed, err = m.u32("suppressed"); err != nil {
		return r, err
	}
	if r.Verdict.LagMs, err = m.u32("lag_ms"); err != nil {
		return r, err
	}
	if r.Verdict.FormatVersion, err = m.u8("format_version"); err != nil {
		return r, err
	}
	rn, err := m.str("rung")
	if err != nil {
		return r, err
	}
	rg, ok := ParseRung(rn)
	if !ok {
		return r, fmt.Errorf("unknown rung %q", rn)
	}
	r.Verdict.Rung = rg
	if r.Verdict.ThresholdVersion, err = m.u16("threshold_version"); err != nil {
		return r, err
	}
	return r, nil
}

// ParseAction is the inverse of Action.String.
func ParseAction(s string) (Action, bool) {
	for i, n := range actionNames {
		if n == s {
			return Action(i), true
		}
	}
	return 0, false
}

// ParseRung is the inverse of Rung.String.
func ParseRung(s string) (Rung, bool) {
	for i, n := range rungNames {
		if n == s {
			return Rung(i), true
		}
	}
	return 0, false
}

// ---- JSON object access ---------------------------------------------------------

type object map[string]json.RawMessage

func decodeObject(line []byte) (object, error) {
	dec := json.NewDecoder(bytes.NewReader(line))
	var m object
	if err := dec.Decode(&m); err != nil {
		return nil, err
	}
	if m == nil {
		return nil, fmt.Errorf("line is not an object")
	}
	return m, nil
}

func (m object) raw(k string) (json.RawMessage, error) {
	v, ok := m[k]
	if !ok {
		return nil, fmt.Errorf("missing field %s", k)
	}
	return v, nil
}

func (m object) str(k string) (string, error) {
	v, err := m.raw(k)
	if err != nil {
		return "", err
	}
	var s string
	if err := json.Unmarshal(v, &s); err != nil {
		return "", fmt.Errorf("field %s not a string", k)
	}
	return s, nil
}

// number returns the integer text of a field, which may be a JSON number or a string.
func (m object) number(k string) (string, error) {
	v, err := m.raw(k)
	if err != nil {
		return "", err
	}
	var n json.Number
	if err := json.Unmarshal(v, &n); err == nil {
		return n.String(), nil
	}
	var s string
	if err := json.Unmarshal(v, &s); err == nil {
		return s, nil
	}
	return "", fmt.Errorf("field %s is not a number", k)
}

func (m object) i64(k string) (int64, error) {
	s, err := m.number(k)
	if err != nil {
		return 0, err
	}
	x, err := strconv.ParseInt(s, 10, 64)
	if err != nil {
		return 0, fmt.Errorf("field %s not i64", k)
	}
	return x, nil
}

func (m object) u64(k string) (uint64, error) {
	s, err := m.number(k)
	if err != nil {
		return 0, err
	}
	x, err := strconv.ParseUint(s, 10, 64)
	if err != nil {
		return 0, fmt.Errorf("field %s not u64", k)
	}
	return x, nil
}

func (m object) u32(k string) (uint32, error) {
	s, err := m.number(k)
	if err != nil {
		return 0, err
	}
	x, err := strconv.ParseUint(s, 10, 32)
	if err != nil {
		return 0, fmt.Errorf("field %s not u32", k)
	}
	return uint32(x), nil
}

func (m object) u16(k string) (uint16, error) {
	s, err := m.number(k)
	if err != nil {
		return 0, err
	}
	x, err := strconv.ParseUint(s, 10, 16)
	if err != nil {
		return 0, fmt.Errorf("field %s not u16", k)
	}
	return uint16(x), nil
}

func (m object) u8(k string) (uint8, error) {
	s, err := m.number(k)
	if err != nil {
		return 0, err
	}
	x, err := strconv.ParseUint(s, 10, 8)
	if err != nil {
		return 0, fmt.Errorf("field %s not u8", k)
	}
	return uint8(x), nil
}

func (m object) f64(k string) (float64, error) {
	v, err := m.raw(k)
	if err != nil {
		return 0, err
	}
	var n json.Number
	if err := json.Unmarshal(v, &n); err == nil {
		return ParseFloat(n.String())
	}
	var s string
	if err := json.Unmarshal(v, &s); err == nil {
		x, err := ParseFloat(s)
		if err != nil {
			return 0, fmt.Errorf("field %s: bad float %q", k, s)
		}
		return x, nil
	}
	return 0, fmt.Errorf("field %s is not a float", k)
}
