// Package corpus reads and writes the JSON Lines corpus format (ADR 4,
// SPEC.md §3-4) and runs streams through the Go hot path.
package corpus

import (
	"bufio"
	"bytes"
	"encoding/json"
	"fmt"
	"io"
	"math"
	"strconv"
	"strings"

	"github.com/plausibility/plausibility/go/core"
)

type obj map[string]json.RawMessage

func (o obj) has(k string) bool { v, ok := o[k]; return ok && string(v) != "null" }

func (o obj) str(k string) (string, error) {
	var s string
	err := json.Unmarshal(o[k], &s)
	return s, err
}

func numText(raw json.RawMessage) string {
	s := strings.TrimSpace(string(raw))
	if len(s) > 0 && s[0] == '"' {
		var t string
		_ = json.Unmarshal(raw, &t)
		return t
	}
	return s
}

func (o obj) i64(k string) (int64, error) {
	if !o.has(k) {
		return 0, fmt.Errorf("missing %s", k)
	}
	return strconv.ParseInt(numText(o[k]), 10, 64)
}

func (o obj) u64(k string) (uint64, error) {
	if !o.has(k) {
		return 0, fmt.Errorf("missing %s", k)
	}
	return strconv.ParseUint(numText(o[k]), 10, 64)
}

func (o obj) f64(k string) (float64, error) {
	if !o.has(k) {
		return 0, fmt.Errorf("missing %s", k)
	}
	switch t := numText(o[k]); t {
	case "NaN":
		return math.NaN(), nil
	case "+Inf", "Inf":
		return math.Inf(1), nil
	case "-Inf":
		return math.Inf(-1), nil
	default:
		return strconv.ParseFloat(t, 64)
	}
}

func (o obj) boolean(k string) (bool, error) {
	var b bool
	err := json.Unmarshal(o[k], &b)
	return b, err
}

// Input is one input record.
type Input struct {
	T        string
	Params   core.Params
	Series   uint64
	Config   core.SeriesConfig
	Flags    uint16
	Valid    int64
	Version  uint16
	Sample   core.Sample
	NowNs    int64
	StreamID int64
}

func cfgFrom(o obj, d core.SeriesConfig) (core.SeriesConfig, error) {
	c := d
	var err error
	get := func(k string, fn func() error) {
		if err == nil && o.has(k) {
			err = fn()
		}
	}
	get("interval_ns", func() (e error) { c.IntervalNs, e = o.i64("interval_ns"); return })
	get("max_lag_ns", func() (e error) { c.MaxLagNs, e = o.i64("max_lag_ns"); return })
	get("min", func() (e error) { c.Min, e = o.f64("min"); return })
	get("max", func() (e error) { c.Max, e = o.f64("max"); return })
	get("max_step", func() (e error) { c.MaxStep, e = o.f64("max_step"); return })
	get("counter", func() (e error) { c.Counter, e = o.boolean("counter"); return })
	get("budget", func() error { v, e := o.u64("budget"); c.Budget = uint32(v); return e })
	return c, err
}

// ParseInput parses one input line given the current default config.
func ParseInput(line []byte, d core.SeriesConfig) (Input, error) {
	var o obj
	if err := json.Unmarshal(line, &o); err != nil {
		return Input{}, err
	}
	t, err := o.str("t")
	if err != nil {
		return Input{}, fmt.Errorf("missing t")
	}
	in := Input{T: t}
	switch t {
	case "params":
		p := core.DefaultParams()
		u32 := func(k string, dst *uint32) {
			if err == nil && o.has(k) {
				var v uint64
				v, err = o.u64(k)
				*dst = uint32(v)
			}
		}
		if o.has("window_ns") {
			p.WindowNs, err = o.i64("window_ns")
		}
		u32("global_budget", &p.GlobalBudget)
		u32("max_series", &p.MaxSeries)
		u32("sample_keep", &p.SampleKeep)
		u32("stale_factor", &p.StaleFactor)
		u32("infrequent_factor", &p.InfrequentFactor)
		if err == nil && o.has("cold_enabled") {
			p.ColdEnabled, err = o.boolean("cold_enabled")
		}
		if err == nil {
			p.Default, err = cfgFrom(o, core.DefaultSeriesConfig())
		}
		in.Params = p
	case "config":
		if in.Series, err = o.u64("series"); err == nil {
			in.Config, err = cfgFrom(o, d)
		}
	case "cold":
		var f, ver uint64
		if in.Series, err = o.u64("series"); err == nil {
			if f, err = o.u64("flags"); err == nil {
				if in.Valid, err = o.i64("valid_until_ns"); err == nil && o.has("version") {
					ver, err = o.u64("version")
				}
			}
		}
		in.Flags, in.Version = uint16(f), uint16(ver)
	case "sample":
		s := &in.Sample
		if s.Series, err = o.u64("series"); err == nil {
			if s.EventNs, err = o.i64("event_ns"); err == nil {
				if s.ArrivalNs, err = o.i64("arrival_ns"); err == nil {
					if o.has("seq") {
						s.Seq, err = o.u64("seq")
					}
					if err == nil {
						s.Value, err = o.f64("value")
					}
				}
			}
		}
	case "tick", "flush":
		in.NowNs, err = o.i64("now_ns")
	case "stream":
		in.StreamID, err = o.i64("id")
	default:
		err = fmt.Errorf("unknown record type %q", t)
	}
	return in, err
}

// ParseInputs reads a whole JSONL stream.
func ParseInputs(r io.Reader) ([]Input, error) {
	sc := bufio.NewScanner(r)
	sc.Buffer(make([]byte, 1<<20), 1<<24)
	d := core.DefaultSeriesConfig()
	var v []Input
	n := 0
	for sc.Scan() {
		n++
		line := bytes.TrimSpace(sc.Bytes())
		if len(line) == 0 {
			continue
		}
		in, err := ParseInput(line, d)
		if err != nil {
			return nil, fmt.Errorf("line %d: %w", n, err)
		}
		if in.T == "params" {
			d = in.Params.Default
		}
		v = append(v, in)
	}
	return v, sc.Err()
}

// RunStream processes inputs through a fresh Go filter.
func RunStream(inputs []Input) []core.Output {
	var f *core.Filter
	var out []core.Output
	sink := func(o *core.Output) { out = append(out, *o) }
	for i := range inputs {
		in := &inputs[i]
		if in.T == "params" {
			f = core.New(in.Params)
			continue
		}
		if f == nil {
			f = core.New(core.DefaultParams())
		}
		switch in.T {
		case "config":
			f.Configure(in.Series, in.Config)
		case "cold":
			f.SetCold(in.Series, in.Flags, in.Valid, in.Version)
		case "sample":
			f.Observe(&in.Sample, sink)
		case "tick":
			f.Tick(in.NowNs, sink)
		case "flush":
			f.Flush(in.NowNs, sink)
		}
	}
	return out
}

func fmtF(v float64) string {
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

// WriteOutput renders one output record as a JSON line (no newline).
func WriteOutput(o *core.Output) string {
	v := o.Verdict
	return fmt.Sprintf(`{"series":"%d","kind":"%s","time_ns":%d,"first_ns":%d,"last_ns":%d,"value":%s,"count":%d,"sum":%s,"min":%s,"max":%s,"confidence":%d,"flags":%d,"action":"%s","suppressed":%d,"lag_ms":%d,"rung":"%s","format_version":%d,"threshold_version":%d}`,
		o.Series, o.Kind, o.TimeNs, o.FirstNs, o.LastNs, fmtF(o.Value), o.Count, fmtF(o.Sum), fmtF(o.Min), fmtF(o.Max),
		v.Confidence, v.Flags, v.Action, v.Suppressed, v.LagMs, v.Rung, v.FormatVersion, v.ThresholdVersion)
}

func lookup(names []string, s string) (int, error) {
	for i, n := range names {
		if n == s {
			return i, nil
		}
	}
	return 0, fmt.Errorf("unknown name %q", s)
}

var kinds = []string{"sample", "run", "summary", "dropped", "missing"}
var actions = []string{"pass", "annotate", "dedup", "summarise", "sample"}
var rungs = []string{"pass", "dedup", "summarise", "sample"}

// ParseOutput parses one output line.
func ParseOutput(line []byte) (core.Output, error) {
	var o obj
	var out core.Output
	if err := json.Unmarshal(line, &o); err != nil {
		return out, err
	}
	var err error
	u := func(k string) uint64 {
		if err != nil {
			return 0
		}
		var v uint64
		v, err = o.u64(k)
		return v
	}
	i := func(k string) int64 {
		if err != nil {
			return 0
		}
		var v int64
		v, err = o.i64(k)
		return v
	}
	fl := func(k string) float64 {
		if err != nil {
			return 0
		}
		var v float64
		v, err = o.f64(k)
		return v
	}
	name := func(k string, names []string) int {
		if err != nil {
			return 0
		}
		var s string
		if s, err = o.str(k); err != nil {
			return 0
		}
		var n int
		n, err = lookup(names, s)
		return n
	}
	out.Series = u("series")
	out.Kind = core.Kind(name("kind", kinds))
	out.TimeNs, out.FirstNs, out.LastNs = i("time_ns"), i("first_ns"), i("last_ns")
	out.Value = fl("value")
	out.Count = uint32(u("count"))
	out.Sum, out.Min, out.Max = fl("sum"), fl("min"), fl("max")
	out.Verdict = core.Verdict{Confidence: uint8(u("confidence")), Flags: uint16(u("flags")), Action: core.Action(name("action", actions)),
		Suppressed: uint32(u("suppressed")), LagMs: uint32(u("lag_ms")), Rung: core.Rung(name("rung", rungs)),
		FormatVersion: uint8(u("format_version")), ThresholdVersion: uint16(u("threshold_version"))}
	return out, err
}

func feq(a, b float64) bool {
	return (math.IsNaN(a) && math.IsNaN(b)) || math.Float64bits(a) == math.Float64bits(b)
}

// Equal compares field by field, floats by bit pattern with all NaNs equal.
func Equal(a, b *core.Output) bool {
	return a.Series == b.Series && a.Kind == b.Kind && a.TimeNs == b.TimeNs && a.FirstNs == b.FirstNs && a.LastNs == b.LastNs &&
		feq(a.Value, b.Value) && a.Count == b.Count && feq(a.Sum, b.Sum) && feq(a.Min, b.Min) && feq(a.Max, b.Max) && a.Verdict == b.Verdict
}

// Compare returns an error describing the first mismatch.
func Compare(expected, actual []core.Output) error {
	for i := 0; i < len(expected) && i < len(actual); i++ {
		if !Equal(&expected[i], &actual[i]) {
			return fmt.Errorf("record %d differs:\n expected %s\n actual   %s", i, WriteOutput(&expected[i]), WriteOutput(&actual[i]))
		}
	}
	if len(expected) != len(actual) {
		return fmt.Errorf("record count differs: expected %d actual %d", len(expected), len(actual))
	}
	return nil
}
