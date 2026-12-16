package core

import (
	"math"
	"math/rand/v2"
	"testing"
)

func gaugeCfg() SeriesConfig { return DefaultSeriesConfig() }

func counterCfg() SeriesConfig {
	c := DefaultSeriesConfig()
	c.Kind = KindCounter
	c.Min = 0
	return c
}

const sec = int64(1_000_000_000)

func collect(f func(Sink)) []Record {
	var out []Record
	f(func(r *Record) { out = append(out, *r) })
	return out
}

func sample(series uint64, event, arrival int64, v float64) *Sample {
	return &Sample{Series: series, EventNs: event, ArrivalNs: arrival, Value: v}
}

func TestCleanSampleIsPass(t *testing.T) {
	f := NewFilter(DefaultTable(), 8)
	f.Register(1, gaugeCfg())
	recs := collect(func(s Sink) { f.Observe(sample(1, sec, sec, 42), s) })
	if len(recs) != 1 {
		t.Fatalf("%d records", len(recs))
	}
	r := recs[0]
	if r.Verdict.Flags != 0 || r.Verdict.Action != ActionPass || r.Verdict.Confidence != 255 || r.Kind != KindSampleRecord {
		t.Errorf("clean record = %+v", r.Verdict)
	}
}

func TestHazardFlags(t *testing.T) {
	cases := []struct {
		name string
		cfg  SeriesConfig
		seq  []Sample
		want uint16 // flag that must be set on the last record
	}{
		{"delayed", gaugeCfg(), []Sample{{EventNs: 0, ArrivalNs: 5 * sec, Value: 1}}, FlagDelayed},
		{"corrupted-skew", gaugeCfg(), []Sample{{EventNs: 3 * sec, ArrivalNs: 0, Value: 1}}, FlagCorrupted},
		{"nan", gaugeCfg(), []Sample{{EventNs: sec, ArrivalNs: sec, Value: math.NaN()}}, FlagCorrupted},
		{"inf", gaugeCfg(), []Sample{{EventNs: sec, ArrivalNs: sec, Value: math.Inf(1)}}, FlagOverflow},
		{"counter-negative", counterCfg(), []Sample{{EventNs: sec, ArrivalNs: sec, Value: -1}}, FlagOverflow},
		{"bounds", func() SeriesConfig { c := gaugeCfg(); c.Max = 10; return c }(),
			[]Sample{{EventNs: sec, ArrivalNs: sec, Value: 11}}, FlagCorrupted},
		{"counter-wrap", counterCfg(), []Sample{
			{EventNs: sec, ArrivalNs: sec, Value: 100},
			{EventNs: 2 * sec, ArrivalNs: 2 * sec, Value: 5},
		}, FlagOverflow},
		{"gauge-step", func() SeriesConfig { c := gaugeCfg(); c.MaxStep = 10; return c }(), []Sample{
			{EventNs: sec, ArrivalNs: sec, Value: 1},
			{EventNs: 2 * sec, ArrivalNs: 2 * sec, Value: 100},
		}, FlagCorrupted},
		{"out-of-order", gaugeCfg(), []Sample{
			{EventNs: 5 * sec, ArrivalNs: 5 * sec, Value: 1},
			{EventNs: 4 * sec, ArrivalNs: 5 * sec, Value: 1},
		}, FlagOutOfOrder},
		{"out-of-order-seq", gaugeCfg(), []Sample{
			{EventNs: sec, ArrivalNs: sec, HasSeq: true, Seq: 7, Value: 1},
			{EventNs: 2 * sec, ArrivalNs: 2 * sec, HasSeq: true, Seq: 7, Value: 1},
		}, FlagOutOfOrder},
		{"infrequent", gaugeCfg(), []Sample{
			{EventNs: sec, ArrivalNs: sec, Value: 1},
			{EventNs: 30 * sec, ArrivalNs: 30 * sec, Value: 1},
		}, FlagInfrequent},
	}
	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) {
			f := NewFilter(DefaultTable(), 8)
			f.Register(1, c.cfg)
			var last Record
			for i := range c.seq {
				s := c.seq[i]
				s.Series = 1
				recs := collect(func(sink Sink) { f.Observe(&s, sink) })
				if len(recs) > 0 {
					last = recs[len(recs)-1]
				}
			}
			if last.Verdict.Flags&c.want == 0 {
				t.Fatalf("flags %#x, want %#x set", last.Verdict.Flags, c.want)
			}
			if last.Verdict.Confidence == 255 {
				t.Errorf("confidence not reduced")
			}
		})
	}
}

func TestMissingFiresOnceInDeadlineOrder(t *testing.T) {
	f := NewFilter(DefaultTable(), 8)
	// Interval 10 s, missing factor 3: deadline = arrival + 30 s.
	for _, id := range []uint64{30, 10, 20} {
		f.Register(id, gaugeCfg())
	}
	f.Observe(sample(30, 0, 1*sec, 1), func(*Record) {})
	f.Observe(sample(10, 0, 1*sec, 1), func(*Record) {})
	f.Observe(sample(20, 0, 2*sec, 1), func(*Record) {})
	recs := collect(func(s Sink) { f.Tick(100*sec, s) })
	if len(recs) != 3 {
		t.Fatalf("%d missing records, want 3", len(recs))
	}
	wantOrder := []uint64{10, 30, 20} // deadlines 31 s, 31 s (tie broken by id), 32 s
	for i, r := range recs {
		if r.Kind != KindMissing || r.Series != wantOrder[i] {
			t.Errorf("record %d: kind %s series %d", i, r.Kind.Name(), r.Series)
		}
		if r.Verdict.Flags != FlagMissing || r.Verdict.Confidence != 0 {
			t.Errorf("record %d flags %#x", i, r.Verdict.Flags)
		}
		if !math.IsNaN(r.Value) || r.Count != 0 {
			t.Errorf("record %d not a missing shape", i)
		}
	}
	if again := collect(func(s Sink) { f.Tick(200*sec, s) }); len(again) != 0 {
		t.Errorf("missing fired twice: %d", len(again))
	}
}

func TestTickBeforeDeadlineAndEarlierTicksIgnored(t *testing.T) {
	f := NewFilter(DefaultTable(), 8)
	f.Register(1, gaugeCfg())
	f.Observe(sample(1, 0, sec, 1), func(*Record) {})
	if recs := collect(func(s Sink) { f.Tick(20*sec, s) }); len(recs) != 0 {
		t.Fatal("fired before deadline")
	}
	if recs := collect(func(s Sink) { f.Tick(40*sec, s) }); len(recs) != 1 {
		t.Fatal("did not fire at deadline")
	}
	f.Observe(sample(1, 50*sec, 50*sec, 1), func(*Record) {})
	if recs := collect(func(s Sink) { f.Tick(10*sec, s) }); len(recs) != 0 {
		t.Fatal("earlier tick was not ignored")
	}
}

func TestTooRapidWalksTheLadder(t *testing.T) {
	f := NewFilter(DefaultTable(), 8)
	c := gaugeCfg()
	c.Budget = 4 // derived budget would be 2 * (1 s / 10 s) = 0, clamped to 4
	f.Register(1, c)
	var recs []Record
	sink := func(r *Record) { recs = append(recs, *r) }
	// 300 samples in one window: counts 1..300 cross budget 4, 16, 64.
	for i := 0; i < 300; i++ {
		v := float64(i) // distinct values: no dedup merge at the dedup rung
		f.Observe(sample(1, int64(i), int64(i)*1_000_000, v), sink)
	}
	rung, _ := f.RungOf(1)
	if rung != RungSample {
		t.Fatalf("rung %v, want sample", rung)
	}
	var sawDedup, sawSummarise, sawSample bool
	for _, r := range recs {
		if r.Verdict.Flags&FlagTooRapid == 0 && r.Count > 1 {
			continue
		}
		switch r.Verdict.Rung {
		case RungDedup:
			sawDedup = true
		case RungSummarise:
			sawSummarise = true
		case RungSample:
			sawSample = true
		}
	}
	if !sawDedup || !sawSummarise || !sawSample {
		t.Errorf("ladder rungs seen: dedup %v summarise %v sample %v", sawDedup, sawSummarise, sawSample)
	}
}

func TestDedupRunCollapsesIdenticalValues(t *testing.T) {
	f := NewFilter(DefaultTable(), 8)
	c := gaugeCfg()
	c.Budget = 4
	f.Register(1, c)
	var recs []Record
	sink := func(r *Record) { recs = append(recs, *r) }
	for i := 0; i < 8; i++ { // counts 5..8 are at the dedup rung
		f.Observe(sample(1, int64(i), int64(i)*1_000_000, 7), sink)
	}
	f.Flush(sink)
	var run *Record
	for i := range recs {
		if recs[i].Kind == KindRun {
			run = &recs[i]
		}
	}
	if run == nil {
		t.Fatalf("no run record in %d records", len(recs))
	}
	if run.Verdict.Action != ActionDedup || run.Verdict.Suppressed != run.Count-1 || run.Verdict.Flags&FlagSummarised == 0 {
		t.Errorf("run verdict %+v count %d", run.Verdict, run.Count)
	}
}

func TestCapFailsOpen(t *testing.T) {
	f := NewFilter(DefaultTable(), 2)
	var recs []Record
	sink := func(r *Record) { recs = append(recs, *r) }
	for id := uint64(1); id <= 3; id++ {
		f.Observe(sample(id, sec, sec, 1), sink)
	}
	last := recs[len(recs)-1]
	if last.Verdict.Flags != FlagUnchecked || last.Verdict.Action != ActionAnnotate || last.Verdict.Rung != RungPass {
		t.Errorf("over-cap record %+v", last.Verdict)
	}
	if f.Contains(3) || f.Stats().OverCapSamples != 1 {
		t.Error("over-cap series was tracked")
	}
}

func TestColdRequiredMarksUnchecked(t *testing.T) {
	tab := DefaultTable()
	tab.ColdMode = ColdRequired
	tab.ColdValidUntilNs = 0
	f := NewFilter(tab, 4)
	f.Register(1, gaugeCfg())
	recs := collect(func(s Sink) { f.Observe(sample(1, sec, sec, 1), s) })
	if recs[0].Verdict.Flags != FlagUnchecked {
		t.Errorf("flags %#x", recs[0].Verdict.Flags)
	}
}

func TestFlushOrderAndSummaryAccounting(t *testing.T) {
	f := NewFilter(DefaultTable(), 4)
	c := gaugeCfg()
	c.Budget = 1
	f.Register(2, c)
	f.Register(1, c)
	var recs []Record
	sink := func(r *Record) { recs = append(recs, *r) }
	for i := 0; i < 40; i++ {
		f.Observe(sample(2, int64(i), int64(i)*1_000_000, float64(i)), sink)
		f.Observe(sample(1, int64(i), int64(i)*1_000_000, float64(i)), sink)
	}
	before := len(recs)
	f.Flush(sink)
	if len(recs) == before {
		t.Fatal("flush emitted nothing")
	}
	if recs[before].Series != 2 {
		t.Errorf("flush first series %d, want registration order (2)", recs[before].Series)
	}
}

// Property: every sample is accounted for exactly once (sum of 1+suppressed over
// non-missing records equals samples observed), SUMMARISED iff suppressed > 0, and the
// hot path never sets cold-path bits (SPEC.md 1, 5).
func TestAccountingProperty(t *testing.T) {
	rng := rand.New(rand.NewPCG(1, 2))
	for trial := 0; trial < 50; trial++ {
		tab := DefaultTable()
		tab.SampleKeep = uint32(1 + rng.IntN(5))
		f := NewFilter(tab, 6)
		for id := uint64(1); id <= 4; id++ {
			c := gaugeCfg()
			if id%2 == 0 {
				c = counterCfg()
			}
			c.Budget = uint32(1 + rng.IntN(8))
			f.Register(id, c)
		}
		var samples, accounted uint64
		var bad string
		sink := func(r *Record) {
			if r.Kind == KindMissing {
				return
			}
			accounted += 1 + uint64(r.Verdict.Suppressed)
			if (r.Verdict.Flags&FlagSummarised != 0) != (r.Verdict.Suppressed > 0) {
				bad = "SUMMARISED iff suppressed > 0 violated"
			}
			if r.Verdict.Flags&^(FlagHazardMaskForTest|FlagSummarised) != 0 {
				bad = "reserved or cold bit set by hot path"
			}
		}
		arrival := int64(0)
		for i := 0; i < 3000; i++ {
			arrival += int64(rng.IntN(20_000_000))
			s := Sample{
				Series:    uint64(1 + rng.IntN(5)), // 5 ids, cap 6: includes repeats
				EventNs:   arrival - int64(rng.IntN(50_000_000)),
				ArrivalNs: arrival,
				Value:     float64(rng.IntN(5)),
			}
			if rng.IntN(10) == 0 {
				s.Value = math.NaN()
			}
			samples++
			f.Observe(&s, sink)
			if rng.IntN(50) == 0 {
				f.Tick(arrival, sink)
			}
		}
		f.Flush(sink)
		if bad != "" {
			t.Fatalf("trial %d: %s", trial, bad)
		}
		if accounted != samples {
			t.Fatalf("trial %d: accounted %d of %d samples", trial, accounted, samples)
		}
	}
}

// FlagHazardMaskForTest is the set of hot-path bits (all hazards except 2, 9, 10 which
// are cold, and the UNCHECKED marker which is allowed for the over-cap path).
const FlagHazardMaskForTest = FlagMissing | FlagOverflow | FlagCorrupted | FlagOutOfOrder |
	FlagTooRapid | FlagInfrequent | FlagDelayed | FlagUnchecked
