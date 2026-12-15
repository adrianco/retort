package core

import (
	"bufio"
	"encoding/json"
	"fmt"
	"io"
	"math"
	"strconv"
)

// Op is one line of the hot-path input stream (SPEC.md §7).
type Op struct {
	Kind    string // reset, sample, cold, tick, flush
	Config  Config
	Sample  Sample
	Name    string
	Version uint32
	Flags   uint16
	ValidNs int64
	NowNs   int64
}

func parseFloat(raw json.RawMessage) (float64, error) {
	var s string
	if err := json.Unmarshal(raw, &s); err == nil {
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
	return strconv.ParseFloat(string(raw), 64) // correctly rounded
}

func parseU64(raw json.RawMessage) (uint64, error) {
	if raw == nil {
		return 0, nil
	}
	var s string
	if err := json.Unmarshal(raw, &s); err == nil {
		return strconv.ParseUint(s, 10, 64)
	}
	return strconv.ParseUint(string(raw), 10, 64)
}

func parseI64(raw json.RawMessage) (int64, error) {
	var s string
	if err := json.Unmarshal(raw, &s); err == nil {
		return strconv.ParseInt(s, 10, 64)
	}
	return strconv.ParseInt(string(raw), 10, 64)
}

func parseConfig(m map[string]json.RawMessage) (Config, error) {
	c := DefaultConfig()
	var err error
	gi := func(k string, dst *int64) {
		if v, ok := m[k]; ok && err == nil {
			*dst, err = parseI64(v)
		}
	}
	gf := func(k string, dst *float64) {
		if v, ok := m[k]; ok && err == nil {
			*dst, err = parseFloat(v)
		}
	}
	ms, b, gb, sk, es, wu, tv := int64(c.MaxSeries), int64(c.Budget), int64(c.GlobalBudget), int64(c.SampleKeep),
		int64(c.EwmaShift), int64(c.Warmup), int64(c.ThresholdVer)
	gi("max_series", &ms)
	gi("window_ns", &c.WindowNs)
	gi("budget", &b)
	gi("global_budget", &gb)
	gi("sample_keep", &sk)
	gf("value_limit", &c.ValueLimit)
	gf("overflow_limit", &c.OverflowLimit)
	gf("max_step", &c.MaxStep)
	gi("ewma_shift", &es)
	gi("warmup", &wu)
	gi("infrequent_num", &c.InfrequentNum)
	gi("infrequent_den", &c.InfrequentDen)
	gi("stale_factor", &c.StaleFactor)
	gi("delay_factor", &c.DelayFactor)
	gi("delay_slack_ns", &c.DelaySlackNs)
	gi("max_lag_ns", &c.MaxLagNs)
	gi("threshold_version", &tv)
	if v, ok := m["cold_enabled"]; ok {
		_ = json.Unmarshal(v, &c.ColdEnabled)
	}
	c.MaxSeries, c.Budget, c.GlobalBudget, c.SampleKeep = int(ms), uint32(b), uint32(gb), uint32(sk)
	c.EwmaShift, c.Warmup, c.ThresholdVer = uint32(es), uint32(wu), uint16(tv)
	return c, err
}

// ParseOp parses one input line.
func ParseOp(line []byte) (Op, error) {
	var m map[string]json.RawMessage
	if err := json.Unmarshal(line, &m); err != nil {
		return Op{}, err
	}
	var op Op
	if err := json.Unmarshal(m["op"], &op.Kind); err != nil {
		return op, err
	}
	var err error
	switch op.Kind {
	case "reset":
		var cm map[string]json.RawMessage
		if raw, ok := m["config"]; ok {
			if err = json.Unmarshal(raw, &cm); err != nil {
				return op, err
			}
		}
		op.Config, err = parseConfig(cm)
	case "sample":
		s := &op.Sample
		if s.Series, err = parseU64(m["series"]); err != nil {
			return op, err
		}
		if s.Seq, err = parseU64(m["seq"]); err != nil {
			return op, err
		}
		if s.EventNs, err = parseI64(m["event_ns"]); err != nil {
			return op, err
		}
		if s.ArrivalNs, err = parseI64(m["arrival_ns"]); err != nil {
			return op, err
		}
		if s.Value, err = parseFloat(m["value"]); err != nil {
			return op, err
		}
		var kind string
		_ = json.Unmarshal(m["kind"], &kind)
		if kind == "counter" {
			s.Kind = Counter
		}
		_ = json.Unmarshal(m["name"], &op.Name)
		op.Version = 1
		if v, ok := m["version"]; ok {
			_ = json.Unmarshal(v, &op.Version)
		}
	case "cold":
		if op.Sample.Series, err = parseU64(m["series"]); err != nil {
			return op, err
		}
		var fl uint64
		if fl, err = parseU64(m["flags"]); err != nil {
			return op, err
		}
		op.Flags = uint16(fl)
		op.ValidNs, err = parseI64(m["valid_until_ns"])
	case "tick":
		op.NowNs, err = parseI64(m["now_ns"])
	case "flush":
	default:
		err = fmt.Errorf("unknown op %q", op.Kind)
	}
	return op, err
}

func fmtFloat(v float64) string {
	switch {
	case math.IsNaN(v):
		return `"NaN"`
	case math.IsInf(v, 1):
		return `"+Inf"`
	case math.IsInf(v, -1):
		return `"-Inf"`
	}
	return strconv.FormatFloat(v, 'g', -1, 64) // shortest round-trip
}

// MarshalRecord renders a record as one JSON line (no newline).
func MarshalRecord(r *Record) []byte {
	v := r.Verdict
	return []byte(fmt.Sprintf(`{"kind":"%s","series":"%d","first_ns":%d,"last_ns":%d,"value":%s,"count":%d,"sum":%s,"min":%s,"max":%s,"confidence":%d,"flags":%d,"action":"%s","suppressed":%d,"lag_ms":%d,"rung":"%s","format_version":%d,"threshold_version":%d}`,
		RecordKindNames[r.Kind], r.Series, r.FirstNs, r.LastNs, fmtFloat(r.Value), r.Count,
		fmtFloat(r.Sum), fmtFloat(r.Min), fmtFloat(r.Max), v.Confidence, v.Flags, v.Action,
		v.Suppressed, v.LagMs, RungNames[v.Rung], v.FormatVersion, v.ThresholdVersion))
}

// ParseRecord parses one output line.
func ParseRecord(line []byte) (Record, error) {
	var m map[string]json.RawMessage
	if err := json.Unmarshal(line, &m); err != nil {
		return Record{}, err
	}
	var r Record
	str := func(k string) string { var s string; _ = json.Unmarshal(m[k], &s); return s }
	idx := func(names []string, s string) (int, error) {
		for i, n := range names {
			if n == s {
				return i, nil
			}
		}
		return 0, fmt.Errorf("unknown name %q", s)
	}
	k, err := idx(RecordKindNames[:], str("kind"))
	if err != nil {
		return r, err
	}
	r.Kind = RecordKind(k)
	a, err := idx(ActionNames[:], str("action"))
	if err != nil {
		return r, err
	}
	rg, err := idx(RungNames[:], str("rung"))
	if err != nil {
		return r, err
	}
	if r.Series, err = parseU64(m["series"]); err != nil {
		return r, err
	}
	ints := map[string]*int64{}
	var first, last, count, conf, flags, sup, lag, fv, tv int64
	for key, p := range map[string]*int64{"first_ns": &first, "last_ns": &last, "count": &count, "confidence": &conf,
		"flags": &flags, "suppressed": &sup, "lag_ms": &lag, "format_version": &fv, "threshold_version": &tv} {
		ints[key] = p
		if *p, err = parseI64(m[key]); err != nil {
			return r, fmt.Errorf("%s: %w", key, err)
		}
	}
	for key, p := range map[string]*float64{"value": &r.Value, "sum": &r.Sum, "min": &r.Min, "max": &r.Max} {
		if *p, err = parseFloat(m[key]); err != nil {
			return r, fmt.Errorf("%s: %w", key, err)
		}
	}
	r.FirstNs, r.LastNs, r.Count = first, last, uint32(count)
	r.Verdict = Verdict{uint8(conf), Action(a), uint16(flags), uint32(sup), uint32(lag), uint8(fv), uint8(rg), uint16(tv)}
	return r, nil
}

func feq(a, b float64) bool {
	return (math.IsNaN(a) && math.IsNaN(b)) || math.Float64bits(a) == math.Float64bits(b)
}

// RecordsEqual compares field by field, f64 by bit pattern with all NaNs equal.
func RecordsEqual(a, b *Record) bool {
	return a.Kind == b.Kind && a.Series == b.Series && a.FirstNs == b.FirstNs && a.LastNs == b.LastNs &&
		feq(a.Value, b.Value) && a.Count == b.Count && feq(a.Sum, b.Sum) && feq(a.Min, b.Min) &&
		feq(a.Max, b.Max) && a.Verdict == b.Verdict
}

// RunStream reads ops from r and writes records as JSON Lines to w.
func RunStream(r io.Reader, out func(*Record)) error {
	sc := bufio.NewScanner(r)
	sc.Buffer(make([]byte, 1<<20), 1<<24)
	f := New(DefaultConfig())
	for sc.Scan() {
		line := sc.Bytes()
		if len(line) == 0 {
			continue
		}
		op, err := ParseOp(line)
		if err != nil {
			return fmt.Errorf("%w in %s", err, line)
		}
		switch op.Kind {
		case "reset":
			f = New(op.Config)
		case "sample":
			f.Observe(&op.Sample, out)
		case "cold":
			f.ApplyCold(op.Sample.Series, op.Flags, op.ValidNs)
		case "tick":
			f.Tick(op.NowNs, out)
		case "flush":
			f.Flush(out)
		}
	}
	return sc.Err()
}
