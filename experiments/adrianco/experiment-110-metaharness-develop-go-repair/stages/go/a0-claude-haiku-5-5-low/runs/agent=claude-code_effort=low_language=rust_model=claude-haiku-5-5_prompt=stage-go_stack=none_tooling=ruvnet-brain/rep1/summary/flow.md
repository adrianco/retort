# Flow

The dominant flow for this stage is a metric data point entering the OpenTelemetry
Collector `plausibility` processor and leaving with a verdict attached.

```mermaid
sequenceDiagram
    participant Prev as Prev consumer (OTLP metrics)
    participant Proc as processor.consume
    participant Filter as core.Filter
    participant Next as Next consumer
    Prev->>Proc: ConsumeMetrics(md)
    loop each numeric gauge/sum data point
        Proc->>Filter: Observe(Sample{series,event_ns,arrival_ns,value}, emit)
        Filter-->>Proc: emit(*Record) verdict(s)
        Proc->>Proc: append gauge data point + plausibility.* attributes
    end
    Proc->>Filter: Tick(now, emit)
    Filter-->>Proc: emit(*Record) missing-series verdicts
    Proc-->>Next: ConsumeMetrics(out)
    Note over Proc,Next: Shutdown -> Filter.Flush -> final aggregates forwarded
```

A numeric data point is hashed to a 64-bit series id, then passed to `core.Filter.Observe`,
which applies the seven hot-path checks and the spike ladder and emits one or more verdict
records (a single sample, or a run/summary when the ladder suppresses). Each emitted record
becomes an output gauge data point carrying the 12 `plausibility.*` attributes. After the
batch, `Tick` emits missing-update verdicts for overdue series, and `Shutdown` flushes
pending aggregates. `Σ(1 + suppressed)` over the output equals the input sample count.

Deviations / notes:
- The processor is guarded by a single mutex because `core.Filter` is single-threaded by design.
- Non-numeric metric types (histograms, summaries, exponential histograms) are copied through unchanged.
- Output points are always gauges, even for monotonic sums; the monotonic flag only selects counter rules.
- **No panic-recovery path:** ADR 3 / R25 call for recovering from a hot-path panic by passing the data through UNCHECKED, but the `consume` loop has no `recover()` — a panic in `Observe`/`emit` would propagate out of the processor rather than fail open. See findings.
