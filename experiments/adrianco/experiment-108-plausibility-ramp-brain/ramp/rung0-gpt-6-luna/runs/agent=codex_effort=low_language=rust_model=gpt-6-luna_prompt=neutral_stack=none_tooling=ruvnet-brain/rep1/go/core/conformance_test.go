package core

import "testing"

// This corpus mirrors the Rust reference's shared stream-edge golden cases.
func TestGoldenCorpus(t *testing.T) {
	cfg := DefaultConfig()
	cfg.MaxSeries = 1
	c := New(cfg)
	cases := []struct {
		in   Input
		want uint16
	}{
		{Input{SeriesID: 1, EventTimeNS: 1_000_000_000, ArrivalTimeNS: 1_000_000_000, Sequence: 5, Value: 100, Counter: true}, 0},
		{Input{SeriesID: 1, EventTimeNS: 900_000_000, ArrivalTimeNS: 1_100_000_000, Sequence: 4, Value: 2, Counter: true}, OutOfOrder | Overflowed},
		{Input{SeriesID: 2}, Unchecked},
	}
	for i, tc := range cases {
		v := c.Observe(tc.in)
		if v.Flags&tc.want != tc.want {
			t.Fatalf("case %d: flags=%#x want bits %#x", i, v.Flags, tc.want)
		}
	}
}
