package core

import "testing"

// BenchmarkObserve100k measures ns/op with 100 000 active series; run with
// -benchmem to confirm zero allocations per sample.
func BenchmarkObserve100k(b *testing.B) {
	const n = 100_000
	cfg := DefaultConfig()
	cfg.MaxSeries = n
	cfg.DefaultSeries.ExpectedIntervalNs = 1_000_000_000
	cfg.DefaultSeries.LagLimitNs = 2_000_000_000
	c := New(cfg)
	var sink uint64
	emit := func(r *Record) { sink += uint64(r.Verdict.Confidence) }
	for i := uint64(0); i < n; i++ {
		c.Observe(&Sample{Series: i * 7919, A: 1_000_000, HasSeq: true, V: 1}, emit)
	}
	b.ReportAllocs()
	b.ResetTimer()
	for i := 0; i < b.N; i++ {
		j := int64(i % n)
		k := int64(i/n) + 1
		t := k*1_000_000_000 + j*1000
		c.Observe(&Sample{Series: uint64(j) * 7919, T: t, A: t + 1_000_000, HasSeq: true, Seq: k, V: float64(k)}, emit)
	}
	_ = sink
}

func TestNoAllocPerSample(t *testing.T) {
	cfg := DefaultConfig()
	cfg.MaxSeries = 100
	c := New(cfg)
	var sink uint64
	emit := func(r *Record) { sink += uint64(r.Verdict.Confidence) }
	var i int64
	allocs := testing.AllocsPerRun(1000, func() {
		i++
		c.Observe(&Sample{Series: uint64(i % 50), T: i * 1000, A: i * 1000, V: float64(i)}, emit)
	})
	if allocs != 0 {
		t.Fatalf("%v allocations per sample", allocs)
	}
}
