// Canonical JSON encoding (SPEC.md §9).
//
// Native Go counterpart of plausibility-util's canonical writer. The golden
// corpus compares byte-for-byte, so this must mirror the Rust output exactly:
//
//   - f64: Rust's Display format (shortest round-trip, positional notation,
//     never exponent form) with ".0" appended when the text has no '.'/'e'/'E';
//     specials become the strings "NaN" / "+Inf" / "-Inf".
//   - strings: Rust's escape set (\" \\ \n \r \t \b \f and < 0x20 as \u00xx);
//     everything else, including non-ASCII, passes through as UTF-8.
//   - integers: plain decimal.
//   - objects: insertion order, no whitespace.

package core

import (
	"fmt"
	"math"
	"strconv"
	"strings"
)

func writeF64(sb *strings.Builder, x float64) {
	if math.IsNaN(x) {
		writeStr(sb, "NaN")
	} else if math.IsInf(x, 1) {
		writeStr(sb, "+Inf")
	} else if math.IsInf(x, -1) {
		writeStr(sb, "-Inf")
	} else {
		s := strconv.FormatFloat(x, 'f', -1, 64)
		if !strings.ContainsAny(s, ".eE") {
			s += ".0"
		}
		sb.WriteString(s)
	}
}

func writeStr(sb *strings.Builder, s string) {
	sb.WriteByte('"')
	for _, c := range s {
		switch c {
		case '"':
			sb.WriteString("\\\"")
		case '\\':
			sb.WriteString("\\\\")
		case '\n':
			sb.WriteString("\\n")
		case '\r':
			sb.WriteString("\\r")
		case '\t':
			sb.WriteString("\\t")
		case 0x08:
			sb.WriteString("\\b")
		case 0x0c:
			sb.WriteString("\\f")
		default:
			if c < 0x20 {
				fmt.Fprintf(sb, "\\u%04x", c)
			} else {
				sb.WriteRune(c)
			}
		}
	}
	sb.WriteByte('"')
}

func writeI64(sb *strings.Builder, n int64) {
	sb.WriteString(strconv.FormatInt(n, 10))
}

func writeU64(sb *strings.Builder, n uint64) {
	sb.WriteString(strconv.FormatUint(n, 10))
}

// keyValue writes `,` (unless first) + "key":
func keyValue(sb *strings.Builder, first *bool, key string) {
	if *first {
		*first = false
	} else {
		sb.WriteByte(',')
	}
	writeStr(sb, key)
	sb.WriteByte(':')
}

// ValueToJSON renders one f64 per the §9 value encoding (number or special
// string). Exported for the differential tooling.
func ValueToJSON(v float64) string {
	var sb strings.Builder
	writeF64(&sb, v)
	return sb.String()
}

func verdictToJSON(sb *strings.Builder, v *Verdict) {
	sb.WriteByte('{')
	first := true
	keyValue(sb, &first, "confidence")
	writeI64(sb, int64(v.Confidence))
	keyValue(sb, &first, "action")
	writeStr(sb, ActionName(v.Action))
	keyValue(sb, &first, "flags")
	writeI64(sb, int64(v.Flags))
	keyValue(sb, &first, "suppressed")
	writeI64(sb, int64(v.Suppressed))
	keyValue(sb, &first, "lag_ms")
	writeI64(sb, int64(v.LagMs))
	keyValue(sb, &first, "format_version")
	writeI64(sb, int64(v.FormatVersion))
	keyValue(sb, &first, "rung")
	writeI64(sb, int64(v.Rung))
	keyValue(sb, &first, "threshold_version")
	writeI64(sb, int64(v.ThresholdVersion))
	sb.WriteByte('}')
}

// RecordToJSON renders one record in the §9.2 expected-output shape. Field
// order matches the Rust reference exactly (kind, series_id, verdict, then
// the payload fields per kind).
func RecordToJSON(rec Record) string {
	var sb strings.Builder
	sb.WriteByte('{')
	first := true
	keyValue(&sb, &first, "kind")
	writeStr(&sb, rec.Kind.Name())
	keyValue(&sb, &first, "series_id")
	writeStr(&sb, strconv.FormatUint(rec.SeriesID, 10))
	keyValue(&sb, &first, "verdict")
	verdictToJSON(&sb, &rec.Verdict)

	p := &rec.Payload
	switch rec.Kind {
	case RecordSample:
		keyValue(&sb, &first, "value")
		writeF64(&sb, p.Value)
		keyValue(&sb, &first, "event_time_ns")
		writeI64(&sb, p.EventTimeNs)
		keyValue(&sb, &first, "arrival_time_ns")
		writeI64(&sb, p.ArrivalTimeNs)
		if p.HasSeq {
			keyValue(&sb, &first, "seq")
			writeU64(&sb, p.Seq)
		}
	case RecordRun:
		keyValue(&sb, &first, "value")
		writeF64(&sb, p.Value)
		keyValue(&sb, &first, "count")
		writeI64(&sb, int64(p.Count))
		keyValue(&sb, &first, "first_event_ns")
		writeI64(&sb, p.FirstEventNs)
		keyValue(&sb, &first, "last_event_ns")
		writeI64(&sb, p.LastEventNs)
		keyValue(&sb, &first, "first_arrival_ns")
		writeI64(&sb, p.FirstArrivalNs)
		keyValue(&sb, &first, "last_arrival_ns")
		writeI64(&sb, p.LastArrivalNs)
	case RecordSummary:
		keyValue(&sb, &first, "count")
		writeI64(&sb, int64(p.Count))
		keyValue(&sb, &first, "sum")
		writeF64(&sb, p.Sum)
		keyValue(&sb, &first, "min")
		writeF64(&sb, p.Min)
		keyValue(&sb, &first, "max")
		writeF64(&sb, p.Max)
		keyValue(&sb, &first, "last")
		writeF64(&sb, p.Last)
		keyValue(&sb, &first, "window_start_ns")
		writeI64(&sb, p.WindowStartNs)
		keyValue(&sb, &first, "window_end_ns")
		writeI64(&sb, p.WindowEndNs)
		keyValue(&sb, &first, "first_arrival_ns")
		writeI64(&sb, p.FirstArrivalNs)
		keyValue(&sb, &first, "last_arrival_ns")
		writeI64(&sb, p.LastArrivalNs)
		keyValue(&sb, &first, "sketch")
		sb.WriteByte('[')
		skFirst := true
		for b, count := range p.Sketch {
			if count == 0 {
				continue
			}
			if !skFirst {
				sb.WriteByte(',')
			}
			skFirst = false
			sb.WriteByte('[')
			writeI64(&sb, int64(b))
			sb.WriteByte(',')
			writeI64(&sb, int64(count))
			sb.WriteByte(']')
		}
		sb.WriteByte(']')
	case RecordMissing:
		keyValue(&sb, &first, "deadline_ns")
		writeI64(&sb, p.DeadlineNs)
	}
	sb.WriteByte('}')
	return sb.String()
}
