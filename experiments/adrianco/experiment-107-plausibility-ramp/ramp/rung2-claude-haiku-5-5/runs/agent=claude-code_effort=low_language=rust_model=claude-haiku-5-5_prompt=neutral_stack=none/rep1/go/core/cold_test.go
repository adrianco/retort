package core

import "testing"

const sec = int64(1_000_000_000)

func coldSpec() SeriesSpec {
	s := DefaultSeriesSpec()
	s.ExpectedIntervalNs = sec
	s.Cold = true
	return s
}

func observeAll(f *Filter, samples []Sample) []Record {
	var out []Record
	for _, s := range samples {
		f.Observe(s, func(r Record) { out = append(out, r) })
	}
	f.Drain(func(r Record) { out = append(out, r) })
	return out
}

func TestColdSeriesWithoutTableIsUnchecked(t *testing.T) {
	f, _ := NewFilter(DefaultConfig())
	f.Register(1, coldSpec())
	recs := observeAll(f, []Sample{{Series: 1, EventNs: sec, ArrivalNs: sec, Value: 1}})
	if len(recs) == 0 || recs[0].Verdict.Flags&FlagUnchecked == 0 {
		t.Fatalf("cold series without table must be UNCHECKED: %+v", recs)
	}
}

func TestInstalledTableStampsFlagsAndVersion(t *testing.T) {
	f, _ := NewFilter(DefaultConfig())
	f.Register(1, coldSpec())
	f.InstallTable(ThresholdTable{Version: 7, ValidUntilNs: 100 * sec,
		ColdFlags: []SeriesFlags{{Series: 1, Flags: FlagCoordination | FlagUnchecked}}})
	recs := observeAll(f, []Sample{{Series: 1, EventNs: sec, ArrivalNs: sec, Value: 1}})
	v := recs[0].Verdict
	if v.Flags&FlagCoordination == 0 || v.Flags&FlagUnchecked != 0 || v.ThresholdVersion != 7 {
		t.Fatalf("unexpected verdict %+v", v)
	}
}

func TestExpiredTableIsUnchecked(t *testing.T) {
	f, _ := NewFilter(DefaultConfig())
	f.Register(1, coldSpec())
	f.InstallTable(ThresholdTable{Version: 2, ValidUntilNs: 5 * sec})
	recs := observeAll(f, []Sample{{Series: 1, EventNs: 6 * sec, ArrivalNs: 6 * sec, Value: 1}})
	if recs[0].Verdict.Flags&FlagUnchecked == 0 {
		t.Fatalf("expired table must leave cold series UNCHECKED")
	}
	f.ClearTable()
	if f.ColdValidAt(0) {
		t.Fatalf("cleared table must not be valid")
	}
}
