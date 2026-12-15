package core

import (
	"math"
	"testing"
)

const S = int64(1_000_000_000)

func smp(series uint64, t, a int64, seq uint64, v float64) Sample {
	return Sample{Series: series, T: t, A: a, HasSeq: true, Seq: seq, Value: v}
}

func obs(c *Core, s Sample) []Record {
	var r []Record
	c.Observe(&s, func(x *Record) { r = append(r, *x) })
	return r
}

func TestCleanSample(t *testing.T) {
	c := New(DefaultConfig())
	r := obs(c, smp(1, S, S, 0, 10))
	if len(r) != 1 || r[0].Verdict.Confidence != 255 || r[0].Verdict.Flags != 0 || r[0].Verdict.FormatVersion != 1 {
		t.Fatalf("%+v", r)
	}
}

func TestVerdictBytes(t *testing.T) {
	v := Verdict{7, 2, 0x0412, 99, 1234, 1, 3, 513}
	b := v.Bytes()
	if b[2] != 0x12 || b[3] != 0x04 || b[4] != 99 || b[8] != 0xd2 || b[9] != 0x04 || b[14] != 1 || b[15] != 2 {
		t.Fatalf("%v", b)
	}
}

func TestChecks(t *testing.T) {
	c := New(DefaultConfig())
	obs(c, smp(1, 5*S, 5*S, 5, 1))
	if r := obs(c, smp(1, 4*S, 6*S, 4, 1)); r[0].Verdict.Flags&OutOfOrder == 0 {
		t.Fatal("ooo")
	}
	if r := obs(c, smp(1, 9*S, 9*S, 9, 1)); r[0].Verdict.Flags&(Missing|TooInfrequent) != Missing|TooInfrequent {
		t.Fatalf("gap %x", r[0].Verdict.Flags)
	}
	if r := obs(c, smp(1, 10*S, 14*S, 10, 1)); r[0].Verdict.Flags&Delayed == 0 || r[0].Verdict.LagMs != 4000 {
		t.Fatal("delayed")
	}
	if r := obs(c, smp(2, S, S, 0, math.NaN())); r[0].Verdict.Flags&Corrupted == 0 {
		t.Fatal("nan")
	}
	if r := obs(c, smp(3, S, S, 0, 5e9)); r[0].Verdict.Flags&Overflowed == 0 {
		t.Fatal("overflow")
	}
}

func TestStalenessOnce(t *testing.T) {
	c := New(DefaultConfig())
	obs(c, smp(1, S, S, 0, 1))
	n := 0
	c.Tick(3*S, func(*Record) { n++ })
	c.Tick(5*S, func(r *Record) {
		n++
		if r.Kind != KindMissing || r.A != 4*S {
			t.Fatalf("%+v", r)
		}
	})
	c.Tick(6*S, func(*Record) { n++ })
	if n != 1 {
		t.Fatalf("n=%d", n)
	}
}

func TestAccountingAndCap(t *testing.T) {
	cfg := DefaultConfig()
	cfg.Budget, cfg.SampleKeep, cfg.MaxSeries = 2, 4, 3
	c := New(cfg)
	var total uint64
	emit := func(r *Record) {
		if r.Kind != KindMissing {
			total += 1 + uint64(r.Verdict.Suppressed)
		}
	}
	for i := int64(0); i < 500; i++ {
		s := smp(uint64(i%5), i*300, i*300, uint64(i), float64(i%3))
		c.Observe(&s, emit)
	}
	c.Flush(emit)
	if total != 500 || c.SeriesCount() > 3 || c.Counters.UncheckedSeries == 0 {
		t.Fatalf("total=%d series=%d unchecked=%d", total, c.SeriesCount(), c.Counters.UncheckedSeries)
	}
}

func TestColdExpiry(t *testing.T) {
	cfg := DefaultConfig()
	cfg.ColdEnabled = true
	c := New(cfg)
	c.SetCold(1, Zeroed|TooRapid, 2*S)
	if r := obs(c, smp(1, S, S, 0, 1)); r[0].Verdict.Flags != Zeroed {
		t.Fatalf("%x", r[0].Verdict.Flags)
	}
	if r := obs(c, smp(1, 3*S, 3*S, 1, 1)); r[0].Verdict.Flags != Unchecked {
		t.Fatalf("%x", r[0].Verdict.Flags)
	}
}

func TestCompareNaNAndBits(t *testing.T) {
	a := `{"x":"NaN","y":1e0,"id":"18446744073709551615"}`
	if d := CompareLines(a, `{"x":"NaN","y":1.0,"id":"18446744073709551615"}`); d != "" {
		t.Fatal(d)
	}
	if CompareLines(a, `{"x":"NaN","y":1.0000000000000002,"id":"18446744073709551615"}`) == "" {
		t.Fatal("must differ")
	}
}
