package core

import (
	"math"
	"testing"
)

const s1 = int64(1000000000)

func collect(f *Filter, ops func(emit func(Record))) []Record {
	var out []Record
	ops(func(r Record) { out = append(out, r) })
	f.Drain(func(r Record) { out = append(out, r) })
	return out
}

func TestWireLayout(t *testing.T) {
	v := Verdict{Confidence: 0x11, Action: 0x22, Flags: 0x4433, Suppressed: 0x88776655, LagMs: 0xccbbaa99, FormatVersion: 1, Rung: 3, ThresholdVersion: 0x0201}
	want := [16]byte{0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0x01, 0x03, 0x01, 0x02}
	if v.Bytes() != want {
		t.Fatalf("got %x want %x", v.Bytes(), want)
	}
}

func TestCleanStreamPasses(t *testing.T) {
	f, _ := NewFilter(DefaultConfig())
	f.Register(1, SeriesSpec{Kind: Gauge, Min: math.Inf(-1), Max: math.Inf(1), ExpectedIntervalNs: s1})
	recs := collect(f, func(emit func(Record)) {
		for i := int64(0); i < 20; i++ {
			f.Observe(Sample{Series: 1, EventNs: i * s1, ArrivalNs: i * s1, Value: float64(i)}, emit)
		}
	})
	if len(recs) != 20 {
		t.Fatalf("got %d records", len(recs))
	}
	for _, r := range recs {
		if r.Verdict.Flags != 0 || r.Verdict.Confidence != 255 || r.Verdict.Action != ActionPass {
			t.Fatalf("unexpected verdict %+v", r.Verdict)
		}
	}
}

func TestMissingFiresOnceAtDeadline(t *testing.T) {
	f, _ := NewFilter(DefaultConfig())
	f.Register(1, SeriesSpec{Kind: Gauge, Min: math.Inf(-1), Max: math.Inf(1), ExpectedIntervalNs: s1})
	recs := collect(f, func(emit func(Record)) {
		f.Observe(Sample{Series: 1, EventNs: 0, ArrivalNs: 0, Value: 5}, emit)
		f.Tick(2*s1, emit)
		f.Tick(4*s1, emit)
		f.Tick(10*s1, emit)
	})
	var missing []Record
	for _, r := range recs {
		if r.Verdict.Flags&FlagMissing != 0 {
			missing = append(missing, r)
		}
	}
	if len(missing) != 1 || missing[0].TimeNs != 3*s1 || missing[0].Value != 5 {
		t.Fatalf("missing records: %+v", missing)
	}
}

func TestDedupAccountsForEverySample(t *testing.T) {
	cfg := DefaultConfig()
	cfg.Budget = 1
	f, _ := NewFilter(cfg)
	f.Register(1, DefaultSeriesSpec())
	recs := collect(f, func(emit func(Record)) {
		for i := int64(0); i < 40; i++ {
			f.Observe(Sample{Series: 1, EventNs: i, ArrivalNs: i, Value: 7}, emit)
		}
	})
	var total uint64
	actions := map[uint8]bool{}
	for _, r := range recs {
		total += r.Count
		actions[r.Verdict.Action] = true
	}
	if total != 40 {
		t.Fatalf("total %d", total)
	}
	for _, a := range []uint8{ActionDedup, ActionSummarise, ActionSample} {
		if !actions[a] {
			t.Fatalf("action %d not produced", a)
		}
	}
}

func TestTableOverflowIsUnchecked(t *testing.T) {
	cfg := DefaultConfig()
	cfg.MaxSeries = 2
	f, _ := NewFilter(cfg)
	recs := collect(f, func(emit func(Record)) {
		f.Observe(Sample{Series: 1, ArrivalNs: 0, Value: 1}, emit)
		f.Observe(Sample{Series: 2, ArrivalNs: 0, Value: 1}, emit)
		f.Observe(Sample{Series: 3, ArrivalNs: 0, Value: 1}, emit)
	})
	if f.UncheckedSeries != 1 || len(recs) != 3 || recs[2].Verdict.Flags&FlagUnchecked == 0 {
		t.Fatalf("unchecked=%d recs=%+v", f.UncheckedSeries, recs)
	}
}

func TestInvalidConfigRejected(t *testing.T) {
	cfg := DefaultConfig()
	cfg.Budget = 0
	if _, err := NewFilter(cfg); err == nil {
		t.Fatal("expected error")
	}
}
