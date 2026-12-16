package plausibilityprocessor

import (
	"bytes"
	"context"
	"math"
	"os"
	"path/filepath"
	"testing"
	"time"

	"go.opentelemetry.io/collector/consumer/consumertest"
	"go.opentelemetry.io/collector/pdata/pcommon"
	"go.opentelemetry.io/collector/pdata/pmetric"

	"plausibility/go/core"
)

// TestGoldenCorpusThroughProcessor replays every golden-corpus stream through the
// Collector processor as OTLP: each sample becomes a one-point batch (a gauge, or a
// cumulative monotonic sum for counters) with the sample's event time as its
// timestamp, its seq in plausibility.seq, and its arrival time as the processor
// clock; tick lines drive the staleness timer and flush is Shutdown. The records read
// back from the OTLP attributes must equal expected.jsonl field by field (all fields
// but the sketch, which OTLP does not carry). The core test (go/core) checks the
// corpus hashes; this test checks the OTLP wrapping adds no divergence.
func TestGoldenCorpusThroughProcessor(t *testing.T) {
	root, _ := filepath.Abs(filepath.Join("..", ".."))
	scen, err := filepath.Glob(filepath.Join(root, "corpus", "*", "input.jsonl"))
	if err != nil || len(scen) == 0 {
		t.Skip("recorded corpus not materialised: run `plausibility-sim corpus update --write` (go/core's test does it)")
	}
	for _, in := range scen {
		dir := filepath.Dir(in)
		t.Run(filepath.Base(dir), func(t *testing.T) { replay(t, dir) })
	}
}

func replay(t *testing.T, dir string) {
	ib, err := os.ReadFile(filepath.Join(dir, "input.jsonl"))
	if err != nil {
		t.Fatal(err)
	}
	eb, err := os.ReadFile(filepath.Join(dir, "expected.jsonl"))
	if err != nil {
		t.Fatal(err)
	}
	lines, err := core.ParseInput(bytes.NewReader(ib))
	if err != nil {
		t.Fatal(err)
	}
	expected, err := core.ParseRecords(bytes.NewReader(eb))
	if err != nil {
		t.Fatal(err)
	}

	// Configuration from the stream's table and series lines.
	cfg := createDefaultConfig()
	cfg.TickInterval, cfg.TickOnBatch, cfg.WireVerdict = 0, false, true
	cfg.Metrics = map[string]SeriesSettings{}
	names := map[uint64]string{}
	counters := map[uint64]bool{}
	for _, l := range lines {
		switch l.Type {
		case core.LineTable:
			tb := l.Table
			cfg.MaxSeries = int(l.MaxSeries)
			cfg.Window = time.Duration(tb.WindowNs)
			cfg.GlobalBudget, cfg.SampleKeep = tb.GlobalBudget, tb.SampleKeep
			cfg.MissingFactor, cfg.InfrequentFactor = tb.MissingFactor, tb.InfrequentFactor
			cfg.ThresholdVersion = tb.Version
			cfg.Penalties = tb.Penalties[:]
			if tb.ColdMode != core.ColdDisabled {
				t.Skip("cold-required corpus streams are not replayable through the processor")
			}
		case core.LineSeries:
			c := l.Config
			if core.SeriesID(l.Name) != l.ID {
				t.Fatalf("series %s: id is not FNV-1a of the name", l.Name)
			}
			names[l.ID] = l.Name
			counters[l.ID] = c.Kind == core.KindCounter
			cfg.Metrics[l.Name] = SeriesSettings{Kind: c.Kind.String(), ExpectedInterval: time.Duration(c.ExpectedIntervalNs),
				Min: f64(c.Min), Max: f64(c.Max), MaxStep: f64(c.MaxStep), MaxLag: time.Duration(c.MaxLagNs),
				MaxSkew: time.Duration(c.MaxSkewNs), Budget: c.Budget}
		}
	}
	if err := cfg.Validate(); err != nil {
		t.Fatal(err)
	}

	sink := new(consumertest.MetricsSink)
	p := newMetricsProcessor(cfg, nil, sink)
	var now int64
	p.e.now = func() int64 { return now }
	var actual []core.Record
	drain := func() {
		for _, md := range sink.AllMetrics() {
			actual = append(actual, toRecords(t, md, 0)...)
		}
		sink.Reset()
	}
	ctx := context.Background()
	for _, l := range lines {
		switch l.Type {
		case core.LineSample:
			s := l.Sample
			name, ok := names[s.Series]
			if !ok {
				t.Fatalf("sample of unnamed series %d", s.Series)
			}
			attrs := map[string]any{}
			if s.HasSeq {
				attrs["plausibility.seq"] = int64(s.Seq)
			}
			md := pmetric.NewMetrics()
			m := md.ResourceMetrics().AppendEmpty().ScopeMetrics().AppendEmpty().Metrics().AppendEmpty()
			m.SetName(name)
			var dp pmetric.NumberDataPoint
			if counters[s.Series] {
				sum := m.SetEmptySum()
				sum.SetIsMonotonic(true)
				sum.SetAggregationTemporality(pmetric.AggregationTemporalityCumulative)
				dp = sum.DataPoints().AppendEmpty()
			} else {
				dp = m.SetEmptyGauge().DataPoints().AppendEmpty()
			}
			dp.SetTimestamp(pcommon.Timestamp(s.EventNs))
			dp.SetDoubleValue(s.Value)
			_ = dp.Attributes().FromRaw(attrs)
			now = s.ArrivalNs
			out, err := p.processMetrics(ctx, md)
			if err != nil {
				t.Fatal(err)
			}
			actual = append(actual, toRecords(t, out, s.ArrivalNs)...)
		case core.LineTick:
			p.e.Tick(ctx, l.NowNs, nil)
			drain()
		case core.LineFlush:
			if err := p.shutdown(ctx); err != nil {
				t.Fatal(err)
			}
			drain()
		case core.LineTable:
			if p.e.f.Stats().Samples > 0 {
				t.Skip("mid-stream table swaps are not replayable through the processor config")
			}
		}
	}
	for i := range expected {
		expected[i].Sketch = core.Sketch{}
	}
	if err := core.CompareRecords(expected, actual); err != nil {
		t.Fatal(err)
	}
	t.Logf("%d records identical through OTLP", len(actual))
}

// toRecords reads records back from processor output. Within one batch the core emits
// closed aggregates before the sample's own record; the processor appends aggregates
// after the batch's points, so samples (no plausibility.kind) are moved last.
func toRecords(t *testing.T, md pmetric.Metrics, arrival int64) []core.Record {
	var aggs, samples []core.Record
	each(md, func(m pmetric.Metric, dp pmetric.NumberDataPoint) {
		a := dp.Attributes()
		r := core.Record{Series: core.SeriesID(SeriesName(m.Name(), a))}
		r.Verdict = core.Verdict{
			Confidence: uint8(intAttr(t, a, AttrConfidence)), Flags: uint16(intAttr(t, a, AttrFlags)),
			Suppressed: uint32(intAttr(t, a, AttrSuppressed)), LagMs: uint32(intAttr(t, a, AttrLagMs)),
			FormatVersion: core.FormatVersion, ThresholdVersion: uint16(intAttr(t, a, AttrThresholdVersion)),
		}
		r.Verdict.Action, _ = core.ActionFromName(strAttr(a, AttrAction))
		r.Verdict.Rung, _ = core.RungFromName(strAttr(a, AttrRung))
		wire, _ := a.Get(AttrVerdict)
		var b [16]byte
		copy(b[:], wire.Bytes().AsRaw())
		if d, err := core.DecodeVerdict(b); err != nil || d != r.Verdict {
			t.Fatalf("wire verdict %v disagrees with attributes %v (%v)", d, r.Verdict, err)
		}
		dbl := func(k string) float64 { v, _ := a.Get(k); return v.Double() }
		kind := strAttr(a, AttrKind)
		if kind == "" {
			v := dp.DoubleValue()
			r.Kind, r.TFirstNs, r.TLastNs, r.EventNs = core.KindSample, arrival, arrival, int64(dp.Timestamp())
			r.Value, r.Count, r.Sum, r.Min, r.Max = v, 1, v, v, v
			samples = append(samples, r)
			return
		}
		r.Kind, _ = core.RecordKindFromName(kind)
		r.TFirstNs, r.TLastNs = intAttr(t, a, AttrFirstArrivalNs), intAttr(t, a, AttrLastArrivalNs)
		r.Count, r.Sum, r.Min, r.Max = uint32(intAttr(t, a, AttrCount)), dbl(AttrSum), dbl(AttrMin), dbl(AttrMax)
		if r.Kind == core.KindMissing {
			if !dp.Flags().NoRecordedValue() || int64(dp.Timestamp()) != r.TFirstNs {
				t.Fatal("missing point must carry no-recorded-value at the deadline")
			}
			r.EventNs, r.Value = int64(dp.StartTimestamp()), math.NaN()
		} else {
			if int64(dp.StartTimestamp()) != r.TFirstNs {
				t.Fatal("aggregate start timestamp is not its first arrival")
			}
			r.EventNs, r.Value = int64(dp.Timestamp()), dp.DoubleValue()
		}
		aggs = append(aggs, r)
	})
	if len(samples) > 1 && arrival != 0 {
		t.Fatalf("one-point batch produced %d sample records", len(samples))
	}
	return append(aggs, samples...)
}
