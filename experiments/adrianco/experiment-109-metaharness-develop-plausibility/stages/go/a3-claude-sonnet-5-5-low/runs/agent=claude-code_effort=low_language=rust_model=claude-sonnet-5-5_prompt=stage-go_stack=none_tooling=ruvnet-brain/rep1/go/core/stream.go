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

// FNV1a64 is the series id of a named series (SPEC.md 3.1).
func FNV1a64(name string) uint64 {
	h := uint64(0xcbf29ce484222325)
	for i := 0; i < len(name); i++ {
		h ^= uint64(name[i])
		h *= 0x100000001b3
	}
	return h
}

// F64Same compares by bit pattern with all NaNs equal (SPEC.md 7.3).
func F64Same(a, b float64) bool {
	return (math.IsNaN(a) && math.IsNaN(b)) || math.Float64bits(a) == math.Float64bits(b)
}

// FormatF64 encodes a float as a JSON number or "NaN", "+Inf", "-Inf".
func FormatF64(v float64) string {
	switch {
	case math.IsNaN(v):
		return `"NaN"`
	case math.IsInf(v, 1):
		return `"+Inf"`
	case math.IsInf(v, -1):
		return `"-Inf"`
	}
	s := strconv.FormatFloat(v, 'g', -1, 64)
	// Keep it a float literal like the Rust writer does.
	for i := 0; i < len(s); i++ {
		if s[i] == '.' || s[i] == 'e' {
			return s
		}
	}
	return s + ".0"
}

func parseF64(raw json.RawMessage) (float64, error) {
	if len(raw) > 0 && raw[0] == '"' {
		var s string
		if err := json.Unmarshal(raw, &s); err != nil {
			return 0, err
		}
		switch s {
		case "NaN":
			return math.NaN(), nil
		case "+Inf":
			return math.Inf(1), nil
		case "-Inf":
			return math.Inf(-1), nil
		}
		return 0, fmt.Errorf("bad float string %q", s)
	}
	return strconv.ParseFloat(string(raw), 64)
}

func parseU64(raw json.RawMessage) (uint64, error) {
	s := string(raw)
	if len(s) > 1 && s[0] == '"' {
		s = s[1 : len(s)-1]
	}
	return strconv.ParseUint(s, 10, 64)
}

// InputKind discriminates InputLine.
type InputKind uint8

const (
	LineTable InputKind = iota
	LineSeries
	LineSample
	LineTick
	LineFlush
)

// InputLine is one parsed line of the JSON Lines input stream (SPEC.md 7.1).
type InputLine struct {
	Kind      InputKind
	Table     Table
	MaxSeries uint64
	SeriesID  uint64
	Name      string
	Cfg       SeriesConfig
	Sample    Sample
	NowNs     int64
}

// ParseInputLine parses one input line.
func ParseInputLine(line []byte) (InputLine, error) {
	var m map[string]json.RawMessage
	if err := json.Unmarshal(line, &m); err != nil {
		return InputLine{}, err
	}
	var err error
	i64 := func(k string) int64 {
		if err != nil {
			return 0
		}
		raw, ok := m[k]
		if !ok {
			err = fmt.Errorf("missing field %s", k)
			return 0
		}
		var v int64
		v, err = strconv.ParseInt(string(raw), 10, 64)
		return v
	}
	u64 := func(k string) uint64 {
		if err != nil {
			return 0
		}
		raw, ok := m[k]
		if !ok {
			err = fmt.Errorf("missing field %s", k)
			return 0
		}
		var v uint64
		v, err = parseU64(raw)
		return v
	}
	f64 := func(k string) float64 {
		if err != nil {
			return 0
		}
		raw, ok := m[k]
		if !ok {
			err = fmt.Errorf("missing field %s", k)
			return 0
		}
		var v float64
		v, err = parseF64(raw)
		return v
	}
	str := func(k string) string {
		if err != nil {
			return ""
		}
		raw, ok := m[k]
		if !ok {
			err = fmt.Errorf("missing field %s", k)
			return ""
		}
		var s string
		err = json.Unmarshal(raw, &s)
		return s
	}
	var out InputLine
	switch typ := str("type"); typ {
	case "table":
		out.Kind = LineTable
		var pen []int
		if raw, ok := m["penalties"]; ok {
			if e := json.Unmarshal(raw, &pen); e != nil || len(pen) != 12 {
				return out, fmt.Errorf("penalties must have 12 entries")
			}
		} else {
			return out, fmt.Errorf("missing field penalties")
		}
		t := DefaultTable()
		for i, p := range pen {
			if p < 0 || p > 255 {
				return out, fmt.Errorf("penalty out of range")
			}
			t.Penalties[i] = uint8(p)
		}
		t.Version = uint16(u64("version"))
		t.WindowNs = i64("window_ns")
		t.GlobalBudget = uint32(u64("global_budget"))
		t.SampleKeep = uint32(u64("sample_keep"))
		t.MissingFactor = i64("missing_factor")
		t.InfrequentFactor = i64("infrequent_factor")
		if str("cold_mode") == "required" {
			t.ColdMode = ColdRequired
		}
		t.ColdValidUntilNs = i64("cold_valid_until_ns")
		out.Table = t
		out.MaxSeries = u64("max_series")
	case "series":
		out.Kind = LineSeries
		out.SeriesID = u64("series")
		out.Name = str("name")
		switch k := str("kind"); k {
		case "gauge":
			out.Cfg.Kind = Gauge
		case "counter":
			out.Cfg.Kind = Counter
		default:
			return out, fmt.Errorf("bad kind %q", k)
		}
		out.Cfg.ExpectedIntervalNs = i64("expected_interval_ns")
		out.Cfg.Min = f64("min")
		out.Cfg.Max = f64("max")
		out.Cfg.MaxStep = f64("max_step")
		out.Cfg.MaxLagNs = i64("max_lag_ns")
		out.Cfg.MaxSkewNs = i64("max_skew_ns")
		out.Cfg.Budget = uint32(u64("budget"))
	case "sample":
		out.Kind = LineSample
		s := Sample{Series: u64("series"), EventNs: i64("event_ns"), ArrivalNs: i64("arrival_ns"), Value: f64("value")}
		if raw, ok := m["seq"]; ok && string(raw) != "null" && err == nil {
			s.HasSeq = true
			s.Seq, err = parseU64(raw)
		}
		out.Sample = s
	case "tick":
		out.Kind = LineTick
		out.NowNs = i64("now_ns")
	case "flush":
		out.Kind = LineFlush
	default:
		if err == nil {
			err = fmt.Errorf("unknown line type %q", typ)
		}
	}
	return out, err
}

// Runner applies input lines to a Filter, creating it on the first table line.
type Runner struct {
	F *Filter
}

// Apply runs one input line, emitting records to out.
func (r *Runner) Apply(l *InputLine, out Sink) error {
	switch l.Kind {
	case LineTable:
		if r.F == nil {
			r.F = NewFilter(l.Table, int(l.MaxSeries))
		} else {
			r.F.SetTable(l.Table)
		}
		return nil
	case LineSeries, LineSample, LineTick, LineFlush:
		if r.F == nil {
			return fmt.Errorf("stream must begin with a table line")
		}
	}
	switch l.Kind {
	case LineSeries:
		r.F.Register(l.SeriesID, l.Cfg)
	case LineSample:
		r.F.Observe(&l.Sample, out)
	case LineTick:
		r.F.Tick(l.NowNs, out)
	case LineFlush:
		r.F.Flush(out)
	}
	return nil
}

// RunStream runs a JSON Lines input stream through a fresh filter.
func RunStream(in io.Reader) ([]Record, error) {
	var recs []Record
	var r Runner
	sc := bufio.NewScanner(in)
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
		if err := r.Apply(&l, func(rec *Record) { recs = append(recs, *rec) }); err != nil {
			return nil, fmt.Errorf("line %d: %w", n, err)
		}
	}
	return recs, sc.Err()
}

// RecordJSON writes a record in the SPEC.md 7.2 form.
func RecordJSON(r *Record) string {
	var b bytes.Buffer
	v := &r.Verdict
	fmt.Fprintf(&b, `{"kind":"%s","series":"%d","t_first_ns":%d,"t_last_ns":%d,"event_ns":%d,"value":%s,"count":%d,"sum":%s,"min":%s,"max":%s,"sketch":[`,
		r.Kind, r.Series, r.TFirstNs, r.TLastNs, r.EventNs, FormatF64(r.Value), r.Count, FormatF64(r.Sum), FormatF64(r.Min), FormatF64(r.Max))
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

// ParseRecord parses a SPEC.md 7.2 record line.
func ParseRecord(line []byte) (Record, error) {
	var m map[string]json.RawMessage
	var r Record
	if err := json.Unmarshal(line, &m); err != nil {
		return r, err
	}
	var err error
	get := func(k string) json.RawMessage {
		raw, ok := m[k]
		if !ok && err == nil {
			err = fmt.Errorf("missing field %s", k)
		}
		return raw
	}
	i64 := func(k string) int64 {
		v, e := strconv.ParseInt(string(get(k)), 10, 64)
		if e != nil && err == nil {
			err = e
		}
		return v
	}
	u := func(k string) uint64 {
		v, e := parseU64(get(k))
		if e != nil && err == nil {
			err = e
		}
		return v
	}
	f := func(k string) float64 {
		v, e := parseF64(get(k))
		if e != nil && err == nil {
			err = e
		}
		return v
	}
	s := func(k string) string {
		var x string
		if e := json.Unmarshal(get(k), &x); e != nil && err == nil {
			err = e
		}
		return x
	}
	var ok bool
	if r.Kind, ok = RecordKindFromName(s("kind")); !ok && err == nil {
		err = fmt.Errorf("bad kind")
	}
	r.Series = u("series")
	r.TFirstNs, r.TLastNs, r.EventNs = i64("t_first_ns"), i64("t_last_ns"), i64("event_ns")
	r.Value, r.Sum, r.Min, r.Max = f("value"), f("sum"), f("min"), f("max")
	r.Count = uint32(u("count"))
	var sk [][2]int64
	if e := json.Unmarshal(get("sketch"), &sk); e != nil && err == nil {
		err = e
	}
	if len(sk) > SketchSlots && err == nil {
		err = fmt.Errorf("bad sketch")
	}
	for i := 0; i < len(sk) && i < SketchSlots; i++ {
		r.Sketch.Keys[i], r.Sketch.Counts[i] = int32(sk[i][0]), uint32(sk[i][1])
		r.Sketch.Len++
	}
	v := &r.Verdict
	v.Confidence = uint8(u("confidence"))
	if v.Action, ok = ActionFromName(s("action")); !ok && err == nil {
		err = fmt.Errorf("bad action")
	}
	v.Flags = uint16(u("flags"))
	v.Suppressed = uint32(u("suppressed"))
	v.LagMs = uint32(u("lag_ms"))
	v.FormatVersion = uint8(u("format_version"))
	if v.Rung, ok = RungFromName(s("rung")); !ok && err == nil {
		err = fmt.Errorf("bad rung")
	}
	v.ThresholdVersion = uint16(u("threshold_version"))
	return r, err
}

// RecordDiff returns the name of the first differing field, or "" if equal (SPEC.md 7.3).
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
