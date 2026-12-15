package core

import "testing"

func TestVerdictWireAndHotPathConformance(t *testing.T) {
	v := Verdict{Confidence: 200, Action: Summarise, Flags: 0x123, Suppressed: 0x12345678, LagMS: 9, FormatVersion: 1, Rung: 2, ThresholdVersion: 0x4567}
	b := v.Bytes()
	if len(b) != 16 || b[2] != 0x23 || b[3] != 1 || b[4] != 0x78 || b[15] != 0x45 {
		t.Fatalf("bad wire bytes: %v", b)
	}
}
func TestOrderWrapAndBoundedFailOpen(t *testing.T) {
	cfg := DefaultConfig()
	cfg.MaxSeries = 1
	c := New(cfg)
	c.Observe(Input{SeriesID: 1, EventTimeNS: 1_000_000_000, ArrivalTimeNS: 1_000_000_000, Sequence: 5, Value: 100, Counter: true})
	v := c.Observe(Input{SeriesID: 1, EventTimeNS: 900_000_000, ArrivalTimeNS: 1_100_000_000, Sequence: 4, Value: 2, Counter: true})
	if v.Flags&OutOfOrder == 0 || v.Flags&Overflowed == 0 {
		t.Fatalf("missing flags: %#x", v.Flags)
	}
	u := c.Observe(Input{SeriesID: 2})
	if u.Flags != Unchecked || c.CardinalityOverflow != 1 {
		t.Fatal("must fail open at cap")
	}
}
func TestMissingTimer(t *testing.T) {
	c := New(DefaultConfig())
	c.Observe(Input{SeriesID: 4})
	if len(c.Tick(6_000_000_000)) != 1 {
		t.Fatal("expected stale series")
	}
}
