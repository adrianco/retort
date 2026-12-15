// Package jsonl reads hot-path input and writes/reads output records in the
// corpus format of ADR 4.
package jsonl

import (
	"bufio"
	"encoding/json"
	"fmt"
	"io"
	"math"
	"strconv"
	"strings"

	"plausibility/core"
)

func parseF(raw json.RawMessage) (float64, error) {
	s := strings.TrimSpace(string(raw))
	if len(s) > 0 && s[0] == '"' {
		var str string
		if err := json.Unmarshal(raw, &str); err != nil {
			return 0, err
		}
		switch str {
		case "NaN":
			return math.NaN(), nil
		case "+Inf":
			return math.Inf(1), nil
		case "-Inf":
			return math.Inf(-1), nil
		}
		return strconv.ParseFloat(str, 64)
	}
	return strconv.ParseFloat(s, 64)
}

func parseID(raw json.RawMessage) (uint64, error) {
	s := strings.Trim(strings.TrimSpace(string(raw)), `"`)
	return strconv.ParseUint(s, 10, 64)
}

type line map[string]json.RawMessage

func applySeriesCfg(m line, c *core.SeriesConfig) error {
	var err error
	if r, ok := m["expected_interval_ns"]; ok {
		err = json.Unmarshal(r, &c.ExpectedIntervalNs)
	}
	if r, ok := m["min"]; ok && err == nil {
		c.Min, err = parseF(r)
	}
	if r, ok := m["max"]; ok && err == nil {
		c.Max, err = parseF(r)
	}
	if r, ok := m["max_step"]; ok && err == nil {
		c.MaxStep, err = parseF(r)
	}
	if r, ok := m["monotonic"]; ok && err == nil {
		err = json.Unmarshal(r, &c.Monotonic)
	}
	if r, ok := m["lag_limit_ns"]; ok && err == nil {
		err = json.Unmarshal(r, &c.LagLimitNs)
	}
	return err
}

func parseConfig(raw json.RawMessage) (core.Config, error) {
	cfg := core.DefaultConfig()
	var m line
	if err := json.Unmarshal(raw, &m); err != nil {
		return cfg, err
	}
	var err error
	i64 := func(k string, dst *int64) {
		if r, ok := m[k]; ok && err == nil {
			err = json.Unmarshal(r, dst)
		}
	}
	u64 := func(k string, dst *uint64) {
		if r, ok := m[k]; ok && err == nil {
			err = json.Unmarshal(r, dst)
		}
	}
	i64("window_ns", &cfg.WindowNs)
	i64("stale_factor", &cfg.StaleFactor)
	i64("infrequent_factor", &cfg.InfrequentFactor)
	u64("budget", &cfg.Budget)
	u64("global_budget", &cfg.GlobalBudget)
	u64("sample_keep", &cfg.SampleKeep)
	if r, ok := m["max_series"]; ok && err == nil {
		err = json.Unmarshal(r, &cfg.MaxSeries)
	}
	if r, ok := m["threshold_version"]; ok && err == nil {
		err = json.Unmarshal(r, &cfg.ThresholdVersion)
	}
	if r, ok := m["cold_required"]; ok && err == nil {
		err = json.Unmarshal(r, &cfg.ColdRequired)
	}
	if r, ok := m["default_series"]; ok && err == nil {
		var d line
		if err = json.Unmarshal(r, &d); err == nil {
			err = applySeriesCfg(d, &cfg.DefaultSeries)
		}
	}
	return cfg, err
}

// RunStream processes an input stream and returns all output records.
func RunStream(r io.Reader) ([]core.Record, error) {
	c := core.New(core.DefaultConfig())
	var out []core.Record
	emit := func(rec *core.Record) { out = append(out, *rec) }
	sc := bufio.NewScanner(r)
	sc.Buffer(make([]byte, 1<<20), 1<<26)
	n := 0
	first := true
	for sc.Scan() {
		n++
		txt := strings.TrimSpace(sc.Text())
		if txt == "" {
			continue
		}
		var m line
		if err := json.Unmarshal([]byte(txt), &m); err != nil {
			return nil, fmt.Errorf("line %d: %w", n, err)
		}
		var err error
		switch {
		case m["config"] != nil:
			if !first {
				return nil, fmt.Errorf("line %d: config must be first", n)
			}
			var cfg core.Config
			if cfg, err = parseConfig(m["config"]); err == nil {
				c = core.New(cfg)
			}
		case m["cfg"] != nil:
			var d line
			if err = json.Unmarshal(m["cfg"], &d); err == nil {
				var id uint64
				sc2 := core.DefaultSeriesConfig()
				if id, err = parseID(d["series"]); err == nil {
					if err = applySeriesCfg(d, &sc2); err == nil {
						c.Configure(id, sc2)
					}
				}
			}
		case m["tick"] != nil:
			var t int64
			if err = json.Unmarshal(m["tick"], &t); err == nil {
				c.Tick(t, emit)
			}
		default:
			var s core.Sample
			if s.Series, err = parseID(m["series"]); err == nil {
				if err = json.Unmarshal(m["t"], &s.T); err == nil {
					if err = json.Unmarshal(m["a"], &s.A); err == nil {
						if q, ok := m["seq"]; ok {
							s.HasSeq = true
							err = json.Unmarshal(q, &s.Seq)
						}
						if err == nil {
							s.V, err = parseF(m["v"])
						}
					}
				}
			}
			if err == nil {
				c.Observe(&s, emit)
			}
		}
		if err != nil {
			return nil, fmt.Errorf("line %d: %w", n, err)
		}
		first = false
	}
	if err := sc.Err(); err != nil {
		return nil, err
	}
	c.Flush(emit)
	return out, nil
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

func WriteRecord(w io.Writer, r *core.Record) {
	v := r.Verdict
	fmt.Fprintf(w, `{"series":"%d","kind":"%s","t0":%d,"t1":%d,"a":%d,"v":%s,"sum":%s,"min":%s,"max":%s,"confidence":%d,"action":%d,"flags":%d,"suppressed":%d,"lag_ms":%d,"format_version":%d,"rung":%d,"threshold_version":%d}`+"\n",
		r.Series, r.Kind.Name(), r.T0, r.T1, r.A, fmtF(r.V), fmtF(r.Sum), fmtF(r.Min), fmtF(r.Max),
		v.Confidence, v.Action, v.Flags, v.Suppressed, v.LagMs, v.FormatVersion, v.Rung, v.ThresholdVersion)
}

// Equal compares records field by field; floats by bit pattern, all NaNs equal.
func Equal(a, b *core.Record) bool {
	fe := func(x, y float64) bool {
		return (math.IsNaN(x) && math.IsNaN(y)) || math.Float64bits(x) == math.Float64bits(y)
	}
	return a.Series == b.Series && a.Kind == b.Kind && a.T0 == b.T0 && a.T1 == b.T1 && a.A == b.A &&
		fe(a.V, b.V) && fe(a.Sum, b.Sum) && fe(a.Min, b.Min) && fe(a.Max, b.Max) && a.Verdict == b.Verdict
}

var kinds = map[string]core.Kind{"sample": core.KindSample, "run": core.KindRun, "summary": core.KindSummary, "missing": core.KindMissing}

// ParseRecords reads expected/output JSONL.
func ParseRecords(r io.Reader) ([]core.Record, error) {
	var out []core.Record
	sc := bufio.NewScanner(r)
	sc.Buffer(make([]byte, 1<<20), 1<<26)
	for sc.Scan() {
		txt := strings.TrimSpace(sc.Text())
		if txt == "" {
			continue
		}
		var m line
		if err := json.Unmarshal([]byte(txt), &m); err != nil {
			return nil, err
		}
		var rec core.Record
		var err error
		var ks string
		_ = json.Unmarshal(m["kind"], &ks)
		k, ok := kinds[ks]
		if !ok {
			return nil, fmt.Errorf("bad kind %q", ks)
		}
		rec.Kind = k
		if rec.Series, err = parseID(m["series"]); err != nil {
			return nil, err
		}
		for _, f := range []struct {
			k string
			p *int64
		}{{"t0", &rec.T0}, {"t1", &rec.T1}, {"a", &rec.A}} {
			if err = json.Unmarshal(m[f.k], f.p); err != nil {
				return nil, err
			}
		}
		for _, f := range []struct {
			k string
			p *float64
		}{{"v", &rec.V}, {"sum", &rec.Sum}, {"min", &rec.Min}, {"max", &rec.Max}} {
			if *f.p, err = parseF(m[f.k]); err != nil {
				return nil, err
			}
		}
		var u uint64
		get := func(k string) uint64 { u = 0; _ = json.Unmarshal(m[k], &u); return u }
		rec.Verdict = core.Verdict{Confidence: uint8(get("confidence")), Action: uint8(get("action")), Flags: uint16(get("flags")),
			Suppressed: uint32(get("suppressed")), LagMs: uint32(get("lag_ms")), FormatVersion: uint8(get("format_version")),
			Rung: uint8(get("rung")), ThresholdVersion: uint16(get("threshold_version"))}
		out = append(out, rec)
	}
	return out, sc.Err()
}
