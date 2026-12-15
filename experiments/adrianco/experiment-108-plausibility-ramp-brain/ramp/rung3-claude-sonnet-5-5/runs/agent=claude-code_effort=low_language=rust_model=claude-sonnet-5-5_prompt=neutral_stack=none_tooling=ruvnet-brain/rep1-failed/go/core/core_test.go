package core

import "testing"

const sec = int64(1_000_000_000)

func run(c *Core, ss []Sample) []Record {
	var out []Record
	for i := range ss {
		c.Observe(&ss[i], func(r *Record) { out = append(out, *r) })
	}
	c.Flush(func(r *Record) { out = append(out, *r) })
	return out
}

func mkCore(budget uint64) *Core {
	cfg := DefaultConfig()
	cfg.Budget = budget
	cfg.MaxSeries = 8
	cfg.DefaultSeries.ExpectedIntervalNs = sec
	cfg.DefaultSeries.LagLimitNs = 2 * sec
	return New(cfg)
}

func TestVerdictBytes(t *testing.T) {
	v := Verdict{Confidence: 7, Action: 3, Flags: 0x0a05, Suppressed: 123456, LagMs: 99, FormatVersion: 1, Rung: 2, ThresholdVersion: 513}
	b := v.Bytes()
	if b[2] != 0x05 || b[3] != 0x0a || b[13] != 2 || b[14] != 1 || b[15] != 2 {
		t.Fatalf("%v", b)
	}
}

func TestChecks(t *testing.T) {
	c := mkCore(100)
	out := run(c, []Sample{
		{Series: 1, T: 0, A: 0, V: 1}, {Series: 1, T: 5 * sec, A: 8 * sec, V: 1},
		{Series: 1, T: 2 * sec, A: 9 * sec, V: 1},
	})
	if out[1].Verdict.Flags&FInfrequent == 0 || out[1].Verdict.Flags&FDelayed == 0 || out[1].Verdict.Confidence != 255-60-80 {
		t.Fatalf("%+v", out[1])
	}
	if out[2].Verdict.Flags&FOutOfOrder == 0 {
		t.Fatalf("%+v", out[2])
	}
}

func TestMissingAndCap(t *testing.T) {
	c := mkCore(100)
	var out []Record
	e := func(r *Record) { out = append(out, *r) }
	c.Observe(&Sample{Series: 1, V: 1}, e)
	c.Tick(2*sec, e)
	c.Tick(4*sec, e)
	c.Tick(5*sec, e)
	if len(out) != 2 || out[1].Kind != KindMissing || out[1].T0 != 3*sec {
		t.Fatalf("%+v", out)
	}
	cfg := DefaultConfig()
	cfg.MaxSeries = 1
	c = New(cfg)
	out = run(c, []Sample{{Series: 1, V: 1}, {Series: 2, V: 1}})
	if out[1].Verdict.Flags != FUnchecked || c.UncheckedOverflow != 1 {
		t.Fatalf("%+v", out)
	}
}

func TestLadderAccounting(t *testing.T) {
	c := mkCore(10)
	var ss []Sample
	for i := int64(0); i < 500; i++ {
		ss = append(ss, Sample{Series: 1, T: i, A: i, V: 7})
	}
	for i := int64(1); i < 4; i++ {
		ss = append(ss, Sample{Series: 1, T: i * sec, A: i * sec, V: float64(i)})
	}
	out := run(c, ss)
	var total uint64
	for _, r := range out {
		total += 1 + uint64(r.Verdict.Suppressed)
		if r.Verdict.Suppressed > 0 && r.Verdict.Flags&FSummarised == 0 {
			t.Fatal("suppression not visible")
		}
	}
	if total != uint64(len(ss)) {
		t.Fatalf("accounted %d of %d", total, len(ss))
	}
}
