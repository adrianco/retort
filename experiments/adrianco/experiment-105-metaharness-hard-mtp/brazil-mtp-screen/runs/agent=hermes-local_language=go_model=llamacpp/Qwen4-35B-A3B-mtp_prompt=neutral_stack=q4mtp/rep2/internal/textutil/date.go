package textutil

import (
	"strings"
	"time"
)

// dateLayouts are the timestamp formats present in the datasets, most
// specific first:
//
//   - "2012-05-19 18:30:00"  Brasileirao/Copa/Libertadores datetime column
//   - "2023-09-24"           BR-Football date column, ISO dates
//   - "29/03/2003"           novo_campeonato_brasileiro Data column (DD/MM/YYYY)
var dateLayouts = []string{
	"2006-01-02 15:04:05",
	"2006-01-02T15:04:05",
	"2006-01-02 15:04",
	"2006-01-02",
	"02/01/2006 15:04:05",
	"02/01/2006",
	"2006/01/02",
}

// timeLayouts are kick-off times stored in a separate column.
var timeLayouts = []string{"15:04:05", "15:04"}

// ParseDate parses a match date in any of the formats used by the datasets.
// It returns ok=false for empty or unparseable values such as "NA" and "-";
// callers keep the raw string and flag the match as data-impaired instead of
// dropping it.
func ParseDate(s string) (t time.Time, ok bool) {
	s = strings.TrimSpace(s)
	if s == "" || s == "NA" || s == "-" || s == "null" {
		return time.Time{}, false
	}
	for _, layout := range dateLayouts {
		if t, err := time.Parse(layout, s); err == nil {
			return t.UTC(), true
		}
	}
	return time.Time{}, false
}

// ParseKickoff combines a date column with a separate time column (the
// BR-Football dataset stores "2023-09-24" and "20:00:00" separately).
func ParseKickoff(dateStr, timeStr string) (t time.Time, ok bool) {
	t, ok = ParseDate(dateStr)
	if !ok {
		return time.Time{}, false
	}
	timeStr = strings.TrimSpace(timeStr)
	if timeStr == "" {
		return t, true
	}
	for _, layout := range timeLayouts {
		if tt, err := time.Parse("2006-01-02 "+layout, t.Format("2006-01-02")+" "+timeStr); err == nil {
			return tt.UTC(), true
		}
	}
	return t, true // date parsed; ignore an unparseable time part
}

// FormatDate renders a parsed date as ISO "2006-01-02", or falls back to the
// raw string when parsing failed.
func FormatDate(t time.Time, raw string) string {
	if t.IsZero() {
		if raw != "" {
			return raw
		}
		return "unknown date"
	}
	return t.Format("2006-01-02")
}
