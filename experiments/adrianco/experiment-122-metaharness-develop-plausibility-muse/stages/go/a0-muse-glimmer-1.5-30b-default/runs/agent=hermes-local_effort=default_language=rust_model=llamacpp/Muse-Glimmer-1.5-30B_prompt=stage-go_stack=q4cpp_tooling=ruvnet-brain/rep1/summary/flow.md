# Flow

The single most representative flow is the OTel Collector processor consuming a batch of metrics — the headline deliverable of the `stage-go` session — which drives the shared Go hot path that must stay byte-identical to the Rust core.

```mermaid
sequenceDiagram
    participant Coll as OTel Collector
    participant Proc as processor.go:ConsumeMetrics
    participant Ser as series.go:metricSeriesID
    participant Filt as core.Filter:Observe
    participant Next as next consumer
    Coll->>Proc: ConsumeMetrics(md)
    Proc->>Proc: lock mutex; defer recover()->stamp UNCHECKED
    loop each data point
        Proc->>Ser: FNV-1a(name + sorted attrs)
        Ser-->>Proc: series id
        Proc->>Filt: Observe(Sample{series,seq,event_ns,arrival_ns,value}, sink)
        Filt->>Filt: judge() 7 hot checks; window + spike ladder
        Filt-->>Proc: 0..N Records (sample/run/summary/dropped)
    end
    Proc->>Filt: Tick(now_ns, sink)
    Filt-->>Proc: MISSING records for stale series
    Proc->>Proc: stamp kept points, RemoveIf suppressed, append aggregates
    Proc->>Next: ConsumeMetrics(md)
```

A metrics batch is consumed under a mutex. Each Gauge/Sum/Histogram/ExpHistogram data point is turned into a `core.Sample` keyed by an FNV-1a hash of the metric name plus its sorted attributes; a per-series monotonic sequence number and the wall-clock arrival time are attached. `Filter.Observe` runs every hot-path check on every sample (corrupt/overflow bounds and step, out-of-order via seq+event time, interval vs the series' own EWMA baseline for infrequent, lag baseline for delayed, window budget for too-rapid) and then routes the sample through the four-rung spike ladder, which decides whether the sample passes, is deduped into a run, summarised with a sketch, or down-sampled — emitting zero or more fixed-size records. After the batch, `Tick(now)` fires one MISSING record per series whose staleness deadline (`last arrival + missing_factor * expected interval`) has passed. The processor stamps the current/kept points with `plausibility.*` attributes, removes suppressed points via `RemoveIf`, appends aggregated and tick records (as synthetic gauges where needed), and forwards the mutated batch to the next consumer.

Deviations from common patterns worth noting, all factual:
- Cold-path hazards (zeroed, coordination, degradation) are never decided here; without a valid cold result every sample is OR-ed with UNCHECKED, so the hot path reports "unknown", not "fine".
- `event_ns` falls back to `arrival` when the data point timestamp is 0, and `arrival_ns` is `time.Now()` taken per point inside the loop — so lag/interval judgements depend on wall-clock timing, unlike the deterministic simulator which supplies fixed times.
- A `defer`/`recover` wraps each consume: on any panic the whole batch is passed through stamped UNCHECKED (confidence 223) rather than dropped, trading a parity guarantee for liveness.
- The Go stream codec re-implements serde_json's deliberately-not-correctly-rounded float parser so the golden-corpus bytes match Rust exactly; parity is asserted field-by-field in `go/stream` `TestGoldenCorpus`.
- No per-sample heap allocation on the steady-state hot path (records are `Copy`/value types; state is pre-reserved), asserted by the Rust `no_alloc` tests; the Go port keeps the same slot/heap structure but relies on the GC.
