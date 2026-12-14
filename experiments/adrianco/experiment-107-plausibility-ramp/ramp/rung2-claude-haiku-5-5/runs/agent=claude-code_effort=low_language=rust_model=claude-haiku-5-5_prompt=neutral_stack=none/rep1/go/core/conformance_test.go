package core

// Conformance against the golden corpus (ADR 4): every corpus scenario must be
// reproduced exactly, field by field, with floats compared by bit pattern.

import (
	"bufio"
	"encoding/json"
	"fmt"
	"math"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"testing"
)

const corpusRoot = "../../corpus"

func parseFloat(v any) (float64, error) {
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
		return 0, fmt.Errorf("bad float string %q", x)
	case nil:
		return 0, fmt.Errorf("null float")
	}
	return 0, fmt.Errorf("bad float %T", v)
}

func jsonLines(path string, fn func(map[string]any) error) error {
	f, err := os.Open(path)
	if err != nil {
		return err
	}
	defer f.Close()
	sc := bufio.NewScanner(f)
	sc.Buffer(make([]byte, 1<<20), 1<<26)
	for sc.Scan() {
		dec := json.NewDecoder(strings.NewReader(sc.Text()))
		dec.UseNumber()
		var m map[string]any
		if err := dec.Decode(&m); err != nil {
			return err
		}
		if err := fn(m); err != nil {
			return err
		}
	}
	return sc.Err()
}

func num(m map[string]any, k string) (int64, error) {
	n, ok := m[k].(json.Number)
	if !ok {
		return 0, fmt.Errorf("field %s is not a number", k)
	}
	return n.Int64()
}

// replay runs an input.jsonl through the filter and returns the records.
func replay(path string) ([]Record, error) {
	var f *Filter
	var out []Record
	emit := func(r Record) { out = append(out, r) }
	err := jsonLines(path, func(m map[string]any) error {
		switch m["op"] {
		case "config":
			cfg := DefaultConfig()
			var err error
			if cfg.MaxSeries, err = toInt(m, "max_series"); err != nil {
				return err
			}
			if cfg.WindowNs, err = num(m, "window_ns"); err != nil {
				return err
			}
			b, _ := num(m, "budget")
			cfg.Budget = uint64(b)
			g, _ := num(m, "global_budget")
			cfg.GlobalBudget = uint64(g)
			k, _ := num(m, "sample_keep")
			cfg.SampleKeep = uint64(k)
			cfg.GapMult, _ = num(m, "gap_mult")
			tv, _ := num(m, "threshold_version")
			cfg.ThresholdVersion = uint16(tv)
			f, err = NewFilter(cfg)
			return err
		case "register":
			spec := DefaultSeriesSpec()
			if m["kind"] == "counter" {
				spec.Kind = Counter
			}
			series, err := num(m, "series")
			if err != nil {
				return err
			}
			for _, p := range []struct {
				k string
				d *float64
			}{{"min", &spec.Min}, {"max", &spec.Max}, {"max_step", &spec.MaxStep}} {
				v, err := parseFloat(m[p.k])
				if err != nil {
					return err
				}
				*p.d = v
			}
			spec.NonNegative, _ = m["non_negative"].(bool)
			if spec.ExpectedIntervalNs, err = num(m, "expected_interval_ns"); err != nil {
				return err
			}
			if spec.MaxLagNs, err = num(m, "max_lag_ns"); err != nil {
				return err
			}
			spec.Cold, _ = m["cold"].(bool)
			f.Register(uint64(series), spec)
			return nil
		case "sample":
			series, err := num(m, "series")
			if err != nil {
				return err
			}
			ev, err := num(m, "event_ns")
			if err != nil {
				return err
			}
			ar, err := num(m, "arrival_ns")
			if err != nil {
				return err
			}
			v, err := parseFloat(m["value"])
			if err != nil {
				return err
			}
			s := Sample{Series: uint64(series), EventNs: ev, ArrivalNs: ar, Value: v}
			if seq, ok := m["seq"].(json.Number); ok {
				s.HasSeq = true
				n, err := strconv.ParseUint(seq.String(), 10, 64)
				if err != nil {
					return err
				}
				s.Seq = n
			}
			f.Observe(s, emit)
			return nil
		case "tick":
			now, err := num(m, "now_ns")
			if err != nil {
				return err
			}
			f.Tick(now, emit)
			return nil
		}
		return fmt.Errorf("unknown op %v", m["op"])
	})
	if err != nil {
		return nil, err
	}
	f.Drain(emit)
	return out, nil
}

func toInt(m map[string]any, k string) (int, error) {
	n, err := num(m, k)
	return int(n), err
}

func sameFloat(a, b float64) bool {
	if math.IsNaN(a) && math.IsNaN(b) {
		return true
	}
	return math.Float64bits(a) == math.Float64bits(b)
}

// compareExpected checks each record against its expected.jsonl line.
func compareExpected(path string, got []Record) error {
	i := 0
	err := jsonLines(path, func(m map[string]any) error {
		if i >= len(got) {
			return fmt.Errorf("expected more records than produced (have %d)", len(got))
		}
		r := got[i]
		i++
		series, err := num(m, "series")
		if err != nil {
			return err
		}
		tm, _ := num(m, "time_ns")
		end, _ := num(m, "end_ns")
		count, _ := num(m, "count")
		want := Record{Series: uint64(series), TimeNs: tm, EndNs: end, Count: uint64(count)}
		floats := map[string]*float64{"value": &want.Value, "sum": &want.Sum, "min": &want.Min, "max": &want.Max}
		for k, p := range floats {
			v, err := parseFloat(m[k])
			if err != nil {
				return fmt.Errorf("record %d field %s: %w", i-1, k, err)
			}
			*p = v
		}
		verdict, _ := m["verdict"].(string)
		b := r.Verdict.Bytes()
		gotHex := fmt.Sprintf("%x", b[:])
		if r.Series != want.Series || r.TimeNs != want.TimeNs || r.EndNs != want.EndNs || r.Count != want.Count ||
			!sameFloat(r.Value, want.Value) || !sameFloat(r.Sum, want.Sum) ||
			!sameFloat(r.Min, want.Min) || !sameFloat(r.Max, want.Max) || gotHex != verdict {
			return fmt.Errorf("record %d differs:\n got %+v %x\nwant %+v %s", i-1, r, b, want, verdict)
		}
		return nil
	})
	if err != nil {
		return err
	}
	if i != len(got) {
		return fmt.Errorf("produced %d records, expected %d", len(got), i)
	}
	return nil
}

func TestConformanceWithGoldenCorpus(t *testing.T) {
	entries, err := os.ReadDir(corpusRoot)
	if err != nil {
		t.Fatalf("corpus missing (run scripts/verify-corpus.sh): %v", err)
	}
	checked := 0
	for _, e := range entries {
		if !e.IsDir() {
			continue
		}
		dir := filepath.Join(corpusRoot, e.Name())
		if _, err := os.Stat(filepath.Join(dir, "expected.jsonl")); err != nil {
			continue
		}
		t.Run(e.Name(), func(t *testing.T) {
			got, err := replay(filepath.Join(dir, "input.jsonl"))
			if err != nil {
				t.Fatalf("replay: %v", err)
			}
			if err := compareExpected(filepath.Join(dir, "expected.jsonl"), got); err != nil {
				t.Fatal(err)
			}
		})
		checked++
	}
	if checked < 12 {
		t.Fatalf("only %d corpus scenarios checked", checked)
	}
}
