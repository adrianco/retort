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

// JSON Lines corpus encoding (ADR 4): numbers, or "NaN", "+Inf", "-Inf";
// series ids are decimal strings.

func parseF(v any) (float64, error) {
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
		return strconv.ParseFloat(x, 64)
	}
	return 0, fmt.Errorf("bad number %v", v)
}

func parseI(v any) (int64, error) {
	switch x := v.(type) {
	case json.Number:
		if i, err := strconv.ParseInt(x.String(), 10, 64); err == nil {
			return i, nil
		}
		f, err := strconv.ParseFloat(x.String(), 64)
		return int64(f), err
	case string:
		return strconv.ParseInt(x, 10, 64)
	}
	return 0, fmt.Errorf("bad int %v", v)
}

func parseU(v any) (uint64, error) {
	switch x := v.(type) {
	case json.Number:
		return strconv.ParseUint(x.String(), 10, 64)
	case string:
		return strconv.ParseUint(x, 10, 64)
	}
	return 0, fmt.Errorf("bad uint %v", v)
}

func decode(line string) (map[string]any, error) {
	d := json.NewDecoder(strings.NewReader(line))
	d.UseNumber()
	var m map[string]any
	return m, d.Decode(&m)
}

// ConfigFromMap reads a {"config":{...}} object.
func ConfigFromMap(m map[string]any) (Config, error) {
	c := DefaultConfig()
	var err error
	i := func(k string, f func(int64)) {
		if v, ok := m[k]; ok && err == nil {
			var n int64
			if n, err = parseI(v); err == nil {
				f(n)
			}
		}
	}
	fl := func(k string, f func(float64)) {
		if v, ok := m[k]; ok && err == nil {
			var n float64
			if n, err = parseF(v); err == nil {
				f(n)
			}
		}
	}
	i("max_series", func(n int64) { c.MaxSeries = int(n) })
	i("window_ns", func(n int64) { c.WindowNs = n })
	i("budget", func(n int64) { c.Budget = uint32(n) })
	i("global_budget", func(n int64) { c.GlobalBudget = uint32(n) })
	i("sample_keep", func(n int64) { c.SampleKeep = uint32(n) })
	i("max_interval_ns", func(n int64) { c.MaxIntervalNs = n })
	i("stale_ns", func(n int64) { c.StaleNs = n })
	i("max_lag_ns", func(n int64) { c.MaxLagNs = n })
	i("threshold_version", func(n int64) { c.ThresholdVersion = uint16(n) })
	fl("min_value", func(n float64) { c.MinValue = n })
	fl("max_value", func(n float64) { c.MaxValue = n })
	fl("max_step", func(n float64) { c.MaxStep = n })
	if b, ok := m["cold_enabled"].(bool); ok {
		c.ColdEnabled = b
	}
	return c, err
}

// SampleFromMap reads one sample line.
func SampleFromMap(m map[string]any) (Sample, error) {
	var s Sample
	var err error
	if s.Series, err = parseU(m["series"]); err != nil {
		return s, err
	}
	if s.T, err = parseI(m["t"]); err != nil {
		return s, err
	}
	if s.A, err = parseI(m["a"]); err != nil {
		return s, err
	}
	if q, ok := m["seq"]; ok {
		if s.Seq, err = parseU(q); err != nil {
			return s, err
		}
		s.HasSeq = true
	}
	if s.Value, err = parseF(m["v"]); err != nil {
		return s, err
	}
	s.Counter, _ = m["counter"].(bool)
	return s, nil
}

func fnum(v float64) string {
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

// RecordJSON encodes a record in the corpus output format.
func RecordJSON(r *Record) string {
	v := r.Verdict
	return fmt.Sprintf(`{"kind":"%s","series":"%d","t_first":%d,"t":%d,"a":%d,"value":%s,"count":%d,"sum":%s,"min":%s,"max":%s,"v":{"confidence":%d,"action":%d,"flags":%d,"suppressed":%d,"lag_ms":%d,"format_version":%d,"rung":%d,"threshold_version":%d}}`,
		r.Kind, r.Series, r.TFirst, r.T, r.A, fnum(r.Value), r.Count, fnum(r.Sum), fnum(r.Min), fnum(r.Max),
		v.Confidence, v.Action, v.Flags, v.Suppressed, v.LagMs, v.FormatVersion, v.Rung, v.ThresholdVersion)
}

// RunStream processes an input.jsonl stream and returns the output lines.
func RunStream(r io.Reader) ([]string, error) {
	var c *Core
	var out []string
	emit := func(rec *Record) { out = append(out, RecordJSON(rec)) }
	sc := bufio.NewScanner(r)
	sc.Buffer(make([]byte, 1<<20), 1<<26)
	n := 0
	for sc.Scan() {
		n++
		line := strings.TrimSpace(sc.Text())
		if line == "" {
			continue
		}
		m, err := decode(line)
		if err != nil {
			return nil, fmt.Errorf("line %d: %w", n, err)
		}
		if cm, ok := m["config"].(map[string]any); ok {
			cfg, err := ConfigFromMap(cm)
			if err != nil {
				return nil, fmt.Errorf("line %d: %w", n, err)
			}
			c = New(cfg)
			continue
		}
		if c == nil {
			c = New(DefaultConfig())
		}
		if t, ok := m["tick"]; ok {
			now, err := parseI(t)
			if err != nil {
				return nil, err
			}
			c.Tick(now, emit)
			continue
		}
		s, err := SampleFromMap(m)
		if err != nil {
			return nil, fmt.Errorf("line %d: %w", n, err)
		}
		c.Observe(&s, emit)
	}
	if c != nil {
		c.Flush(emit)
	}
	return out, sc.Err()
}

// CompareLines compares two output lines field by field; floats by bit pattern
// with every NaN equal (ADR 4). It returns "" when they match.
func CompareLines(a, b string) string {
	ma, err := decode(a)
	if err != nil {
		return err.Error()
	}
	mb, err := decode(b)
	if err != nil {
		return err.Error()
	}
	return cmpVal("", ma, mb)
}

func cmpVal(path string, a, b any) string {
	switch x := a.(type) {
	case map[string]any:
		y, ok := b.(map[string]any)
		if !ok || len(x) != len(y) {
			return path + ": shape differs"
		}
		for k, v := range x {
			if d := cmpVal(path+"/"+k, v, y[k]); d != "" {
				return d
			}
		}
		return ""
	case json.Number, string:
		if sa, ok := a.(string); ok {
			if sb, ok2 := b.(string); ok2 && sa == sb {
				return ""
			}
		}
		fa, e1 := parseF(a)
		fb, e2 := parseF(b)
		if e1 != nil || e2 != nil {
			return path + ": not numbers"
		}
		if math.IsNaN(fa) && math.IsNaN(fb) {
			return ""
		}
		// integers beyond 2^53 are compared exactly
		ia, e3 := parseI(a)
		ib, e4 := parseI(b)
		if e3 == nil && e4 == nil && fa == math.Trunc(fa) && fb == math.Trunc(fb) {
			if ia != ib {
				return fmt.Sprintf("%s: %d != %d", path, ia, ib)
			}
			return ""
		}
		if math.Float64bits(fa) != math.Float64bits(fb) {
			return fmt.Sprintf("%s: %v != %v", path, a, b)
		}
		return ""
	}
	if fmt.Sprint(a) != fmt.Sprint(b) {
		return fmt.Sprintf("%s: %v != %v", path, a, b)
	}
	return ""
}
