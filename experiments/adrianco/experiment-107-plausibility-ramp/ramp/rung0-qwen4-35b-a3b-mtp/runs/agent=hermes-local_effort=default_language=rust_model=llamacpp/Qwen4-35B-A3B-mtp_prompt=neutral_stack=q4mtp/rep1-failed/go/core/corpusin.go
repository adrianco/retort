// Strict reader for the golden-corpus input stream (SPEC.md §9.1).
//
// The corpus is closed: unknown fields are rejected, `series_id` must be a
// decimal string, values are JSON numbers or the special strings "NaN" /
// "+Inf" / "-Inf". Numbers parse directly to the nearest double (Go's
// strconv.ParseFloat is correctly rounded, per SPEC.md §9).
//
// Integer fields accept the same forms the Rust reference accepts
// (plausibility-util Json::as_i64 / as_u64): JSON integers, non-negative
// integers as decimal strings, and (for i64 fields) integer-valued floats.

package core

import (
	"encoding/json"
	"fmt"
	"io"
	"math"
	"strconv"
	"strings"
)

// InputKind identifies a corpus input event.
type InputKind int

const (
	InputSample InputKind = iota
	InputTick
	InputFlush
)

// InputEvent is one parsed corpus input line.
type InputEvent struct {
	Kind   InputKind
	Sample Sample
	NowNs  int64
}

// ParseInputLine parses one line of input.jsonl strictly.
func ParseInputLine(line string) (InputEvent, error) {
	dec := json.NewDecoder(strings.NewReader(line))
	dec.UseNumber()
	var raw map[string]json.RawMessage
	if err := dec.Decode(&raw); err != nil {
		return InputEvent{}, fmt.Errorf("json: %w", err)
	}
	var extra json.RawMessage
	if err := dec.Decode(&extra); err != io.EOF {
		return InputEvent{}, fmt.Errorf("trailing data after JSON value")
	}
	tyRaw, ok := raw["type"]
	if !ok {
		return InputEvent{}, fmt.Errorf("input line: missing or non-string `type`")
	}
	var ty string
	if err := json.Unmarshal(tyRaw, &ty); err != nil {
		return InputEvent{}, fmt.Errorf("input line: `type` must be a string")
	}
	switch ty {
	case "sample":
		return parseSampleInput(raw)
	case "tick", "flush":
		if err := rejectUnknown(raw, "type", "now_ns"); err != nil {
			return InputEvent{}, err
		}
		nowNs, err := parseI64(raw["now_ns"], "now_ns")
		if err != nil {
			return InputEvent{}, err
		}
		kind := InputTick
		if ty == "flush" {
			kind = InputFlush
		}
		return InputEvent{Kind: kind, NowNs: nowNs}, nil
	default:
		return InputEvent{}, fmt.Errorf("input line: unknown event type `%s`", ty)
	}
}

var sampleFields = []string{"type", "series_id", "event_time_ns", "arrival_time_ns", "value", "seq"}

func parseSampleInput(raw map[string]json.RawMessage) (InputEvent, error) {
	if err := rejectUnknown(raw, sampleFields...); err != nil {
		return InputEvent{}, err
	}
	sidRaw, ok := raw["series_id"]
	if !ok {
		return InputEvent{}, fmt.Errorf("input line: `series_id` must be a decimal string")
	}
	var sidStr string
	if err := json.Unmarshal(sidRaw, &sidStr); err != nil {
		return InputEvent{}, fmt.Errorf("input line: `series_id` must be a decimal string")
	}
	seriesID, err := strconv.ParseUint(sidStr, 10, 64)
	if err != nil {
		return InputEvent{}, fmt.Errorf("input line: `series_id` `%s` is not a decimal u64", sidStr)
	}
	eventTimeNs, err := parseI64(raw["event_time_ns"], "event_time_ns")
	if err != nil {
		return InputEvent{}, err
	}
	arrivalTimeNs, err := parseI64(raw["arrival_time_ns"], "arrival_time_ns")
	if err != nil {
		return InputEvent{}, err
	}
	value, err := parseValue(raw["value"], "value")
	if err != nil {
		return InputEvent{}, err
	}
	var hasSeq bool
	var seq uint64
	if seqRaw, ok := raw["seq"]; ok {
		seq, err = parseU64(seqRaw, "seq")
		if err != nil {
			return InputEvent{}, err
		}
		hasSeq = true
	}
	return InputEvent{
		Kind: InputSample,
		Sample: Sample{
			SeriesID:      seriesID,
			EventTimeNs:   eventTimeNs,
			ArrivalTimeNs: arrivalTimeNs,
			Value:         value,
			HasSeq:        hasSeq,
			Seq:           seq,
		},
	}, nil
}

// ParseInput parses a whole input.jsonl document. Line semantics match Rust's
// `str::lines`: a single trailing newline is not a line; blank lines anywhere
// else are rejected.
func ParseInput(text string) ([]InputEvent, error) {
	text = strings.TrimSuffix(text, "\n")
	lines := strings.Split(text, "\n")
	events := make([]InputEvent, 0, len(lines))
	for i, line := range lines {
		if strings.TrimSpace(line) == "" {
			return nil, fmt.Errorf("input line %d: blank line", i+1)
		}
		ev, err := ParseInputLine(line)
		if err != nil {
			return nil, fmt.Errorf("input line %d: %w", i+1, err)
		}
		events = append(events, ev)
	}
	return events, nil
}

// rejectUnknown enforces the closed corpus (SPEC.md §9.1).
func rejectUnknown(raw map[string]json.RawMessage, allowed ...string) error {
	for k := range raw {
		ok := false
		for _, a := range allowed {
			if k == a {
				ok = true
				break
			}
		}
		if !ok {
			return fmt.Errorf("input line: unknown field `%s`", k)
		}
	}
	return nil
}

// parseI64 mirrors plausibility-util Json::as_i64: JSON integers, decimal
// strings, and integer-valued floats within range.
func parseI64(raw json.RawMessage, key string) (int64, error) {
	if len(raw) == 0 {
		return 0, fmt.Errorf("input line: `%s` must be a JSON integer", key)
	}
	var s string
	if err := json.Unmarshal(raw, &s); err == nil {
		v, err := strconv.ParseInt(strings.TrimSpace(s), 10, 64)
		if err != nil {
			return 0, fmt.Errorf("input line: `%s` must be a JSON integer", key)
		}
		return v, nil
	}
	var n json.Number
	if err := json.Unmarshal(raw, &n); err == nil {
		if v, err := n.Int64(); err == nil {
			return v, nil
		}
		if v, err := strconv.ParseUint(n.String(), 10, 64); err == nil && v <= math.MaxInt64 {
			return int64(v), nil
		}
		if f, err := n.Float64(); err == nil && f == math.Trunc(f) && math.Abs(f) < 9.22e18 {
			return int64(f), nil
		}
	}
	return 0, fmt.Errorf("input line: `%s` must be a JSON integer", key)
}

// parseU64 mirrors plausibility-util Json::as_u64: JSON integers (or decimal
// strings); no float forms.
func parseU64(raw json.RawMessage, key string) (uint64, error) {
	if len(raw) == 0 {
		return 0, fmt.Errorf("input line: `%s` must be a non-negative integer", key)
	}
	var s string
	if err := json.Unmarshal(raw, &s); err == nil {
		v, err := strconv.ParseUint(strings.TrimSpace(s), 10, 64)
		if err != nil {
			return 0, fmt.Errorf("input line: `%s` must be a non-negative integer", key)
		}
		return v, nil
	}
	var n json.Number
	if err := json.Unmarshal(raw, &n); err == nil {
		if v, err := strconv.ParseUint(n.String(), 10, 64); err == nil {
			return v, nil
		}
		if v, err := n.Int64(); err == nil && v >= 0 {
			return uint64(v), nil
		}
	}
	return 0, fmt.Errorf("input line: `%s` must be a non-negative integer", key)
}

// parseValue mirrors the Rust driver's §9 value reader: JSON numbers round
// correctly to the nearest double; only the exact special strings are
// accepted (numbers-as-strings are not part of the closed corpus).
func parseValue(raw json.RawMessage, key string) (float64, error) {
	if len(raw) == 0 {
		return 0, fmt.Errorf("input line: `%s` must be a number or \"NaN\"/\"+Inf\"/\"-Inf\"", key)
	}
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
		return 0, fmt.Errorf("input line: `%s` must be a number or \"NaN\"/\"+Inf\"/\"-Inf\"", key)
	}
	var n json.Number
	if err := json.Unmarshal(raw, &n); err == nil {
		f, err := n.Float64()
		if err != nil {
			// Out-of-range exponents saturate to ±Inf in both languages
			// (Rust parses to inf; Go returns ErrRange with the saturated
			// value), so accept the ranged value.
			if ne, ok := err.(*strconv.NumError); ok && ne.Err == strconv.ErrRange {
				return f, nil
			}
			return 0, fmt.Errorf("input line: `%s` is not a valid number", key)
		}
		return f, nil
	}
	return 0, fmt.Errorf("input line: `%s` must be a number or \"NaN\"/\"+Inf\"/\"-Inf\"", key)
}
