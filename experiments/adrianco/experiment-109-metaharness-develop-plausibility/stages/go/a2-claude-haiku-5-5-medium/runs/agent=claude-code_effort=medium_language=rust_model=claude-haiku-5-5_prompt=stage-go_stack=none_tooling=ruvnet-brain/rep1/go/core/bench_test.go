package plausibility_test

import (
	"fmt"
	"testing"

	plausibility "plausibility/core"
)

// BenchmarkObserve mirrors the Rust latency benchmark: 100 000 series, one observe per
// iteration, round-robin over the series, so every sample hits a warm series.
func BenchmarkObserve(b *testing.B) {
	const series = 100_000
	f := plausibility.NewFilter(plausibility.DefaultTable(), series)
	ids := make([]uint64, series)
	for i := range ids {
		ids[i] = plausibility.SeriesID(fmt.Sprintf("bench.%d", i))
		f.Register(ids[i], gaugeCfg())
	}
	emit := func(*plausibility.Record) {}
	var s plausibility.Sample
	b.ReportAllocs()
	b.ResetTimer()
	for i := 0; i < b.N; i++ {
		at := int64(i) * 1000 // 1 µs apart in event and arrival time
		s = plausibility.Sample{Series: ids[i%series], EventNs: at, ArrivalNs: at, Value: float64(i % 1000)}
		f.Observe(&s, emit)
	}
}
