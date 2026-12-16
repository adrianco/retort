package plausibilityprocessor

import (
	"context"
	"math"
	"os"
	"path/filepath"
	"strconv"
	"testing"
	"time"

	"go.opentelemetry.io/collector/component/componenttest"
	"go.opentelemetry.io/collector/consumer/consumertest"
	"go.opentelemetry.io/collector/pdata/pcommon"
	"go.opentelemetry.io/collector/pdata/pmetric"
	"go.opentelemetry.io/collector/processor/processortest"

	"plausibility/core"
	"plausibility/core/stream"
)

type clock struct{ t int64 }

func (c *clock) now() time.Time { return time.Unix(0, c.t) }

// decoded is a record rebuilt from an output data point's OTLP attributes.
type decoded struct {
	rec   core.Record
	flags pmetric.DataPointFlags
	attrs pcommon.Map
}

func decodeAll(t *testing.T, sink *consumertest.MetricsSink) []decoded {
	var out []decoded
	for _, md := range sink.AllMetrics() {
		rms := md.ResourceMetrics()
		for i := 0; i < rms.Len(); i++ {
			sms := rms.At(i).ScopeMetrics()
			for j := 0; j < sms.Len(); j++ {
				ms := sms.At(j).Metrics()
				for k := 0; k < ms.Len(); k++ {
					m := ms.At(k)
					var dps pmetric.NumberDataPointSlice
					switch m.Type() {
					case pmetric.MetricTypeGauge:
						dps = m.Gauge().DataPoints()
					case pmetric.MetricTypeSum:
						dps = m.Sum().DataPoints()
					default:
						continue
					}
					for d := 0; d < dps.Len(); d++ {
						out = append(out, decodeDP(t, dps.At(d)))
					}
				}
			}
		}
	}
	return out
}

func decodeDP(t *testing.T, dp pmetric.NumberDataPoint) decoded {
	a := dp.Attributes()
	get := func(k string) pcommon.Value {
		v, ok := a.Get(k)
		if !ok {
			t.Fatalf("missing attribute %s", k)
		}
		return v
	}
	var wire [16]byte
	copy(wire[:], get(AttrVerdict).Bytes().AsRaw())
	v, err := core.DecodeVerdict(wire)
	if err != nil {
		t.Fatal(err)
	}
	if int64(v.Confidence) != get(AttrConfidence).Int() || v.Action.String() != get(AttrAction).Str() ||
		int64(v.Flags) != get(AttrFlags).Int() || v.Rung.String() != get(AttrRung).Str() ||
		int64(v.Suppressed) != get(AttrSuppressed).Int() || int64(v.LagMs) != get(AttrLagMs).Int() {
		t.Fatal("verdict attributes disagree with the wire record")
	}
	if get(AttrHazards).Slice().Len() == 0 != (v.Flags == 0) {
		t.Fatal("hazards attribute")
	}
	kind, _ := core.ParseRecordKind(get(AttrRecord).Str())
	id, _ := strconv.ParseUint(get(AttrSeries).Str(), 10, 64)
	r := core.Record{Kind: kind, Series: id, EventNs: int64(dp.Timestamp()), Verdict: v}
	if dp.ValueType() == pmetric.NumberDataPointValueTypeInt {
		r.Value = float64(dp.IntValue())
	} else {
		r.Value = dp.DoubleValue()
	}
	if kind == core.KindRun || kind == core.KindSummary {
		r.Count = uint32(get(AttrCount).Int())
		r.Sum, r.Min, r.Max = get(AttrSum).Double(), get(AttrMin).Double(), get(AttrMax).Double()
		r.TFirstNs, r.TLastNs = get(AttrTFirst).Int(), get(AttrTLast).Int()
	}
	return decoded{r, dp.Flags(), a}
}

func same(a, b float64) bool {
	return (math.IsNaN(a) && math.IsNaN(b)) || math.Float64bits(a) == math.Float64bits(b)
}

// TestCorpusThroughCollectorProcessor replays every golden corpus input stream as OTLP
// metrics through the processor (clock = arrival time, ticks and flush driven by the
// stream) and checks that the verdict attributes reproduce expected.jsonl.
func TestCorpusThroughCollectorProcessor(t *testing.T) {
	root, _ := filepath.Abs("../..")
	dirs, _ := filepath.Glob(filepath.Join(root, "corpus", "*", "input.jsonl"))
	if len(dirs) == 0 {
		t.Skip("corpus not materialised: run `cargo run --release -p plausibility-sim -- corpus update --write` (or `go test` in go/core first)")
	}
	for _, in := range dirs {
		dir := filepath.Dir(in)
		t.Run(filepath.Base(dir), func(t *testing.T) { replay(t, dir) })
	}
}

func replay(t *testing.T, dir string) {
	fh, err := os.Open(filepath.Join(dir, "input.jsonl"))
	if err != nil {
		t.Fatal(err)
	}
	lines, err := stream.ReadInput(fh)
	fh.Close()
	if err != nil {
		t.Fatal(err)
	}
	eh, _ := os.Open(filepath.Join(dir, "expected.jsonl"))
	expected, err := stream.ReadRecords(eh)
	eh.Close()
	if err != nil {
		t.Fatal(err)
	}

	cfg := createDefaultConfig()
	cfg.Metrics = map[string]SeriesRule{}
	cfg.TickInterval = 0
	names := map[uint64]string{}
	kinds := map[uint64]core.Kind{}
	for _, l := range lines {
		switch l.Type {
		case stream.LineTable:
			tb := l.Table
			cfg.MaxSeries = int(l.MaxSeries)
			cfg.Table = TableConfig{Version: tb.Version, Window: time.Duration(tb.WindowNs), GlobalBudget: tb.GlobalBudget,
				SampleKeep: tb.SampleKeep, MissingFactor: tb.MissingFactor, InfrequentFactor: tb.InfrequentFactor}
		case stream.LineSeries:
			c := l.Cfg
			mn, mx, st := c.Min, c.Max, c.MaxStep
			cfg.Metrics[l.Name] = SeriesRule{Kind: c.Kind.String(), ExpectedInterval: time.Duration(c.ExpectedIntervalNs),
				Min: &mn, Max: &mx, MaxStep: &st, MaxLag: time.Duration(c.MaxLagNs), MaxSkew: time.Duration(c.MaxSkewNs), Budget: c.Budget}
			names[l.ID] = l.Name
			kinds[l.ID] = c.Kind
			if core.SeriesID(l.Name) != l.ID {
				t.Fatalf("series id of %s is not FNV-1a of its name", l.Name)
			}
		}
	}
	if err := cfg.Validate(); err != nil {
		t.Fatal(err)
	}
	clk := &clock{}
	sink := new(consumertest.MetricsSink)
	p := newProcessor(cfg, sink, nil, clk.now)
	ctx := context.Background()
	for _, l := range lines {
		switch l.Type {
		case stream.LineSample:
			s := l.Sample
			md := pmetric.NewMetrics()
			m := md.ResourceMetrics().AppendEmpty().ScopeMetrics().AppendEmpty().Metrics().AppendEmpty()
			m.SetName(names[s.Series])
			var dp pmetric.NumberDataPoint
			if kinds[s.Series] == core.Counter {
				sm := m.SetEmptySum()
				sm.SetIsMonotonic(true)
				sm.SetAggregationTemporality(pmetric.AggregationTemporalityCumulative)
				dp = sm.DataPoints().AppendEmpty()
			} else {
				dp = m.SetEmptyGauge().DataPoints().AppendEmpty()
			}
			dp.SetTimestamp(pcommon.Timestamp(s.EventNs))
			dp.SetDoubleValue(s.Value)
			if s.HasSeq {
				dp.Attributes().PutInt(cfg.SeqAttribute, int64(s.Seq))
			}
			clk.t = s.ArrivalNs
			if err := p.ConsumeMetrics(ctx, md); err != nil {
				t.Fatal(err)
			}
		case stream.LineTick:
			if err := p.Tick(ctx, time.Unix(0, l.NowNs)); err != nil {
				t.Fatal(err)
			}
		case stream.LineFlush:
			if err := p.Flush(ctx); err != nil {
				t.Fatal(err)
			}
		}
	}
	got := decodeAll(t, sink)
	if len(got) != len(expected) {
		t.Fatalf("records: got %d want %d", len(got), len(expected))
	}
	// Order within a series is preserved; a tick batch is regrouped by metric, so compare per series.
	per := map[uint64][]core.Record{}
	for _, e := range expected {
		per[e.Series] = append(per[e.Series], e)
	}
	idx := map[uint64]int{}
	for n, g := range got {
		r := g.rec
		e := per[r.Series][idx[r.Series]]
		idx[r.Series]++
		ok := e.Kind == r.Kind && e.Verdict == r.Verdict && e.EventNs == r.EventNs && same(e.Value, r.Value)
		if r.Kind == core.KindRun || r.Kind == core.KindSummary {
			ok = ok && e.Count == r.Count && same(e.Sum, r.Sum) && same(e.Min, r.Min) && same(e.Max, r.Max) &&
				e.TFirstNs == r.TFirstNs && e.TLastNs == r.TLastNs
		}
		if r.Kind == core.KindMissing && !g.flags.NoRecordedValue() {
			ok = false
		}
		if !ok {
			t.Fatalf("data point %d (series %d):\n  expected %s\n  got      %s", n, r.Series,
				stream.RecordJSON(&e), stream.RecordJSON(&r))
		}
	}
}

func gaugeBatch(name string, attrs map[string]string, pts [][2]float64) pmetric.Metrics {
	md := pmetric.NewMetrics()
	rm := md.ResourceMetrics().AppendEmpty()
	rm.Resource().Attributes().PutStr("service.name", "api")
	m := rm.ScopeMetrics().AppendEmpty().Metrics().AppendEmpty()
	m.SetName(name)
	g := m.SetEmptyGauge()
	for _, p := range pts {
		dp := g.DataPoints().AppendEmpty()
		for k, v := range attrs {
			dp.Attributes().PutStr(k, v)
		}
		dp.SetTimestamp(pcommon.Timestamp(int64(p[0])))
		dp.SetDoubleValue(p[1])
	}
	return md
}

const sec = int64(time.Second)

func TestFactoryAndConfig(t *testing.T) {
	f := NewFactory()
	if f.Type().String() != "plausibility" {
		t.Fatal(f.Type())
	}
	cfg := f.CreateDefaultConfig().(*Config)
	if err := cfg.Validate(); err != nil {
		t.Fatal(err)
	}
	p, err := f.CreateMetrics(context.Background(), processortest.NewNopSettings(f.Type()), cfg, consumertest.NewNop())
	if err != nil {
		t.Fatal(err)
	}
	if err := p.Start(context.Background(), componenttest.NewNopHost()); err != nil {
		t.Fatal(err)
	}
	if err := p.Shutdown(context.Background()); err != nil {
		t.Fatal(err)
	}
	bad := *cfg
	bad.MaxSeries = 0
	bad.Default.Kind = "histogram"
	if bad.Validate() == nil {
		t.Fatal("invalid config accepted")
	}
	if k := cfg.seriesConfig("x", true).Kind; k != core.Counter {
		t.Fatal("monotonic cumulative sum should be a counter")
	}
}

func TestVerdictAttributesAndHazards(t *testing.T) {
	cfg := createDefaultConfig()
	mx := 100.0
	cfg.Metrics = map[string]SeriesRule{"cpu": {ExpectedInterval: time.Second, Max: &mx}}
	clk := &clock{t: 10 * sec}
	sink := new(consumertest.MetricsSink)
	p := newProcessor(cfg, sink, nil, clk.now)
	ctx := context.Background()
	send := func(ev int64, v float64) decoded {
		sink.Reset()
		if err := p.ConsumeMetrics(ctx, gaugeBatch("cpu", map[string]string{"host": "a"}, [][2]float64{{float64(ev), v}})); err != nil {
			t.Fatal(err)
		}
		d := decodeAll(t, sink)
		if len(d) != 1 {
			t.Fatalf("%d data points", len(d))
		}
		return d[0]
	}
	d := send(10*sec-20e6, 50)
	if d.rec.Verdict.Confidence != 255 || d.rec.Verdict.Action != core.ActionPass || d.rec.Verdict.LagMs != 20 {
		t.Fatalf("%+v", d.rec.Verdict)
	}
	if v, _ := d.attrs.Get("host"); v.Str() != "a" {
		t.Fatal("original attributes lost")
	}
	if d.rec.Series != core.SeriesID("cpu{service.name=api,host=a}") {
		t.Fatal("series identity")
	}
	clk.t = 11 * sec
	if d = send(11*sec-20e6, 500); d.rec.Verdict.Flags&core.Corrupted == 0 || d.rec.Verdict.Action != core.ActionAnnotate {
		t.Fatal("bounds")
	}
	clk.t = 12 * sec
	if d = send(9*sec, 50); d.rec.Verdict.Flags&(core.OutOfOrder|core.Delayed) != core.OutOfOrder|core.Delayed {
		t.Fatalf("ooo/delayed %x", d.rec.Verdict.Flags)
	}
	// Missing: deadline = 12 s + 3 x 1 s.
	sink.Reset()
	p.Tick(ctx, time.Unix(0, 14*sec))
	if sink.DataPointCount() != 0 {
		t.Fatal("missing fired early")
	}
	p.Tick(ctx, time.Unix(0, 15*sec))
	ds := decodeAll(t, sink)
	if len(ds) != 1 || ds[0].rec.Kind != core.KindMissing || !ds[0].flags.NoRecordedValue() || ds[0].rec.Verdict.Confidence != 0 {
		t.Fatalf("%+v", ds)
	}
}

func TestBurstClimbsLadderAndAccounts(t *testing.T) {
	cfg := createDefaultConfig()
	cfg.Metrics = map[string]SeriesRule{"rps": {ExpectedInterval: time.Second}} // budget 4 per window
	clk := &clock{t: 100 * sec}
	sink := new(consumertest.MetricsSink)
	p := newProcessor(cfg, sink, nil, clk.now)
	var pts [][2]float64
	for i := 0; i < 200; i++ {
		pts = append(pts, [2]float64{float64(100*sec - sec/2 + int64(i)*1000), float64(i % 2)})
	}
	if err := p.ConsumeMetrics(context.Background(), gaugeBatch("rps", nil, pts)); err != nil {
		t.Fatal(err)
	}
	if err := p.Shutdown(context.Background()); err != nil {
		t.Fatal(err)
	}
	got := decodeAll(t, sink)
	total, rungs := 0, map[core.Rung]bool{}
	for _, d := range got {
		total += 1 + int(d.rec.Verdict.Suppressed)
		rungs[d.rec.Verdict.Rung] = true
	}
	if total != 200 || len(got) >= 200 || !rungs[core.RungSample] {
		t.Fatalf("total %d records %d rungs %v", total, len(got), rungs)
	}
}

func TestPassthroughAndCardinalityCap(t *testing.T) {
	cfg := createDefaultConfig()
	cfg.MaxSeries = 1
	sink := new(consumertest.MetricsSink)
	p := newProcessor(cfg, sink, nil, (&clock{t: sec}).now)
	md := gaugeBatch("a", nil, [][2]float64{{float64(sec), 1}})
	sm := md.ResourceMetrics().At(0).ScopeMetrics().At(0)
	g2 := sm.Metrics().AppendEmpty()
	g2.SetName("b")
	g2.SetEmptyGauge().DataPoints().AppendEmpty().SetIntValue(7)
	h := sm.Metrics().AppendEmpty()
	h.SetName("latency")
	h.SetEmptyHistogram().DataPoints().AppendEmpty().SetCount(3)
	if err := p.ConsumeMetrics(context.Background(), md); err != nil {
		t.Fatal(err)
	}
	got := decodeAll(t, sink)
	if len(got) != 2 || got[1].rec.Verdict.Flags != core.Unchecked || got[1].rec.Value != 7 {
		t.Fatalf("%+v", got)
	}
	if sink.DataPointCount() != 3 {
		t.Fatal("histogram not passed through")
	}
}

func TestBackgroundTicker(t *testing.T) {
	cfg := createDefaultConfig()
	cfg.TickInterval = 5 * time.Millisecond
	cfg.Default.ExpectedInterval = time.Millisecond
	sink := new(consumertest.MetricsSink)
	p := newProcessor(cfg, sink, nil, nil)
	if err := p.Start(context.Background(), componenttest.NewNopHost()); err != nil {
		t.Fatal(err)
	}
	now := time.Now().UnixNano()
	p.ConsumeMetrics(context.Background(), gaugeBatch("x", nil, [][2]float64{{float64(now), 1}}))
	deadline := time.Now().Add(2 * time.Second)
	for time.Now().Before(deadline) {
		for _, d := range decodeAll(t, sink) {
			if d.rec.Kind == core.KindMissing {
				p.Shutdown(context.Background())
				return
			}
		}
		time.Sleep(5 * time.Millisecond)
	}
	t.Fatal("ticker never fired the missing record")
}
