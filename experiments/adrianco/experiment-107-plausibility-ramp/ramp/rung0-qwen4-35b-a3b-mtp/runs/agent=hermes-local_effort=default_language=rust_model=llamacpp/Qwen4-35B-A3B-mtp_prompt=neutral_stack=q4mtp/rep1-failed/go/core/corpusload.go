// Strict readers for corpus support files: table.json (SPEC.md §9.3 / §7.1)
// and the manifest (SPEC.md §9.4).
//
// The Go port must load table.json identically to every other implementation,
// so the reader mirrors plausibility-spec's table codec: unknown fields are
// rejected, series keys are decimal strings, f64 fields accept JSON numbers
// or the special strings, null means "absent".

package core

import (
	"encoding/json"
	"fmt"
	"math"
	"strconv"
	"strings"
)

// LoadTable parses table.json strictly.
func LoadTable(text string) (*ThresholdTable, error) {
	dec := json.NewDecoder(strings.NewReader(text))
	dec.UseNumber()
	var raw map[string]json.RawMessage
	if err := dec.Decode(&raw); err != nil {
		return nil, fmt.Errorf("table: %w", err)
	}
	t := NewThresholdTable(1)
	for k, v := range raw {
		switch k {
		case "version":
			u, err := parseU64(v, k)
			if err != nil {
				return nil, err
			}
			if u > math.MaxUint16 {
				return nil, fmt.Errorf("table: version out of u16 range")
			}
			t.Version = uint16(u)
		case "window_ns":
			u, err := parseU64(v, k)
			if err != nil {
				return nil, err
			}
			t.WindowNs = u
		case "budget", "global_budget", "sample_keep", "missing_factor", "infrequent_factor":
			u, err := parseU64(v, k)
			if err != nil {
				return nil, err
			}
			if u > math.MaxUint32 {
				return nil, fmt.Errorf("table: %s out of u32 range", k)
			}
			switch k {
			case "budget":
				t.Budget = uint32(u)
			case "global_budget":
				t.GlobalBudget = uint32(u)
			case "sample_keep":
				t.SampleKeep = uint32(u)
			case "missing_factor":
				t.MissingFactor = uint32(u)
			case "infrequent_factor":
				t.InfrequentFactor = uint32(u)
			}
		case "cold_valid":
			b, err := parseBool(v, k)
			if err != nil {
				return nil, err
			}
			t.ColdValid = b
		case "default_expected_interval_ns":
			u, err := parseU64(v, k)
			if err != nil {
				return nil, err
			}
			t.DefaultExpectedIntervalNs = u
		case "series":
			var entries map[string]json.RawMessage
			if err := json.Unmarshal(v, &entries); err != nil {
				return nil, fmt.Errorf("table: series must be a JSON object")
			}
			for sk, sv := range entries {
				id, err := strconv.ParseUint(sk, 10, 64)
				if err != nil {
					return nil, fmt.Errorf("table: series key `%s` is not a decimal string", sk)
				}
				if _, dup := t.Series[id]; dup {
					return nil, fmt.Errorf("table: duplicate series id %d", id)
				}
				e, err := loadEntry(sk, sv)
				if err != nil {
					return nil, err
				}
				t.Series[id] = e
			}
		default:
			return nil, fmt.Errorf("table: unknown field `%s`", k)
		}
	}
	return t, nil
}

func loadEntry(key string, raw json.RawMessage) (SeriesEntry, error) {
	var e SeriesEntry
	var fields map[string]json.RawMessage
	if err := json.Unmarshal(raw, &fields); err != nil {
		return e, fmt.Errorf("table: series `%s` entry must be a JSON object", key)
	}
	for k, v := range fields {
		switch k {
		case "expected_interval_ns":
			if isNull(v) {
				continue
			}
			u, err := parseU64(v, k)
			if err != nil {
				return e, err
			}
			e.ExpectedIntervalNs = &u
		case "min", "max":
			if isNull(v) {
				continue
			}
			f, err := parseOptF64(v, k)
			if err != nil {
				return e, err
			}
			if k == "min" {
				e.Min = &f
			} else {
				e.Max = &f
			}
		case "monotonic":
			if isNull(v) {
				continue
			}
			b, err := parseBool(v, k)
			if err != nil {
				return e, err
			}
			e.Monotonic = &b
		case "sign":
			if isNull(v) {
				continue
			}
			n, err := parseI64(v, k)
			if err != nil {
				return e, err
			}
			if n < -128 || n > 127 {
				return e, fmt.Errorf("table: %s out of i8 range", k)
			}
			s := int8(n)
			e.Sign = &s
		case "max_step":
			if isNull(v) {
				continue
			}
			f, err := parseOptF64(v, k)
			if err != nil {
				return e, err
			}
			e.MaxStep = &f
		case "lag_budget_ns":
			if isNull(v) {
				continue
			}
			u, err := parseU64(v, k)
			if err != nil {
				return e, err
			}
			e.LagBudgetNs = &u
		case "cold_flags":
			u, err := parseU64(v, k)
			if err != nil {
				return e, err
			}
			if u > math.MaxUint16 {
				return e, fmt.Errorf("table: cold_flags out of u16 range")
			}
			e.ColdFlags = uint16(u)
		case "cold_valid_until_ns":
			n, err := parseI64(v, k)
			if err != nil {
				return e, err
			}
			e.ColdValidUntilNs = n
		default:
			return e, fmt.Errorf("table: unknown series field `%s`", k)
		}
	}
	if e.ColdValidUntilNs == NoTime && e.ColdFlags != 0 {
		return e, fmt.Errorf("table: series `%s` has cold_flags but cold_valid_until_ns = NO_TIME", key)
	}
	return e, nil
}

func isNull(raw json.RawMessage) bool {
	return strings.TrimSpace(string(raw)) == "null"
}

// parseBool mirrors plausibility-util Json::as_bool: JSON booleans, plus the
// strings "true" / "false".
func parseBool(raw json.RawMessage, key string) (bool, error) {
	var b bool
	if err := json.Unmarshal(raw, &b); err == nil {
		return b, nil
	}
	var s string
	if err := json.Unmarshal(raw, &s); err == nil {
		switch s {
		case "true":
			return true, nil
		case "false":
			return false, nil
		}
	}
	return false, fmt.Errorf("table: `%s` must be a boolean", key)
}

// parseOptF64 mirrors plausibility-util Json::as_f64: JSON numbers, the
// special strings (and their common spellings), and decimal strings.
func parseOptF64(raw json.RawMessage, key string) (float64, error) {
	var s string
	if err := json.Unmarshal(raw, &s); err == nil {
		switch strings.TrimSpace(s) {
		case "NaN", "nan":
			return math.NaN(), nil
		case "+Inf", "Inf", "inf", "+inf", "infinity":
			return math.Inf(1), nil
		case "-Inf", "-inf", "-infinity":
			return math.Inf(-1), nil
		}
		f, err := strconv.ParseFloat(strings.TrimSpace(s), 64)
		if err != nil {
			return 0, fmt.Errorf("table: `%s` must be a number, special string or null", key)
		}
		return f, nil
	}
	var n json.Number
	if err := json.Unmarshal(raw, &n); err == nil {
		f, err := n.Float64()
		if err != nil {
			if ne, ok := err.(*strconv.NumError); ok && ne.Err == strconv.ErrRange {
				return f, nil
			}
			return 0, fmt.Errorf("table: `%s` must be a number, special string or null", key)
		}
		return f, nil
	}
	// booleans / objects / arrays / null are not numbers here
	return 0, fmt.Errorf("table: `%s` must be a number, special string or null", key)
}

// ManifestRow is one row of corpus/manifest.json (SPEC.md §9.4).
type ManifestRow struct {
	Scenario       string `json:"scenario"`
	Seed           uint64 `json:"seed"`
	ScenarioSha256 string `json:"scenario_sha256"`
	InputSha256    string `json:"input_sha256"`
	ExpectedSha256 string `json:"expected_sha256"`
	Records        uint64 `json:"records"`
}

// LoadManifest parses corpus/manifest.json (a JSON array of rows).
func LoadManifest(text string) ([]ManifestRow, error) {
	dec := json.NewDecoder(strings.NewReader(text))
	dec.DisallowUnknownFields()
	var rows []ManifestRow
	if err := dec.Decode(&rows); err != nil {
		return nil, fmt.Errorf("manifest: %w", err)
	}
	return rows, nil
}
