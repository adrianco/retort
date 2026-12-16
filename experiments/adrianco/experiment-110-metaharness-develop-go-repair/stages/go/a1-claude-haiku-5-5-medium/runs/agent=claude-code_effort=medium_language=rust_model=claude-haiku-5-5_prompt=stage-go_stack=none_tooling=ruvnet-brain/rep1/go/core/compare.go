package core

import (
	"fmt"
	"math"
)

// sameFloat compares by IEEE bit pattern, all NaNs equal (ADR 4, SPEC.md 7.3).
func sameFloat(a, b float64) bool {
	if math.IsNaN(a) && math.IsNaN(b) {
		return true
	}
	return math.Float64bits(a) == math.Float64bits(b)
}

// RecordDiff compares two records field by field, in the order of SPEC.md 7.2, and
// returns the name of the first field that differs ("" if the records are the same).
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
	case !sameFloat(a.Value, b.Value):
		return "value"
	case a.Count != b.Count:
		return "count"
	case !sameFloat(a.Sum, b.Sum):
		return "sum"
	case !sameFloat(a.Min, b.Min):
		return "min"
	case !sameFloat(a.Max, b.Max):
		return "max"
	case !a.Sketch.Equal(&b.Sketch):
		return "sketch"
	case a.Verdict != b.Verdict:
		return "verdict"
	}
	return ""
}

// CompareRecords checks two record lists in order; the error names the first divergence.
func CompareRecords(expected, actual []Record) error {
	n := len(expected)
	if len(actual) < n {
		n = len(actual)
	}
	for i := 0; i < n; i++ {
		if f := RecordDiff(&expected[i], &actual[i]); f != "" {
			return fmt.Errorf("record %d differs in %s:\n  expected %s\n  actual   %s",
				i+1, f, RecordJSON(&expected[i]), RecordJSON(&actual[i]))
		}
	}
	if len(expected) != len(actual) {
		return fmt.Errorf("record count differs: expected %d, actual %d", len(expected), len(actual))
	}
	return nil
}
