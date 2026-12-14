package core

import (
	"math"
	"testing"
)

func TestWireAndChecks(t *testing.T) {
	c := New(DefaultConfig(), 1)
	v := c.Observe(Sample{SeriesID: 1, Sequence: 1, Value: 1})
	b := v.Bytes()
	if len(b) != 16 || b[12] != 1 {
		t.Fatal(b)
	}
	v = c.Observe(Sample{SeriesID: 1, EventTimeNS: 1, ArrivalTimeNS: 2, Sequence: 0, Value: math.Inf(1)})
	if v.Flags&OutOfOrder == 0 || v.Flags&Overflowed == 0 {
		t.Fatal(v)
	}
	v = c.Observe(Sample{SeriesID: 2})
	if v.Flags&Unchecked == 0 {
		t.Fatal(v)
	}
}

func TestFirstSampleMatchesReference(t *testing.T) { c:=New(DefaultConfig(),1); v:=c.Observe(Sample{SeriesID:1,EventTimeNS:1_000_000_000,ArrivalTimeNS:1_000_000_000,Sequence:1,Value:3}); if v.Flags!=0||v.Confidence!=255||v.Action!=0||v.FormatVersion!=1||v.ThresholdVersion!=1 { t.Fatal(v) } }
