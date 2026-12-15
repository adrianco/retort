# Flow

The representative path is the simulator `run`: a sample is generated, delivered with lag, judged by the hot-path `Filter`, aggregated by the spike ladder, then (per batch) analysed by the cold path, and finally scored against ground truth.

```mermaid
sequenceDiagram
    participant CLI as sim/bin/main.rs (run)
    participant Sim as simulate()
    participant Filter as core::Filter
    participant Cold as memory::ColdPath
    participant Score as score::score()

    CLI->>Sim: Scenario (TOML)
    Sim->>Sim: event heap: Emit -> Deliver -> Tick/Batch
    Sim->>Filter: observe(Sample{series,event_ns,arrival_ns,seq,value})
    Filter->>Filter: 7 checks -> flags (lag, order, range, step, counter, rate)
    Filter->>Filter: window + ladder_target(count,budget) -> Rung
    Filter-->>Sim: Output{kind, value, Verdict(confidence,action,flags,rung)}
    Sim->>Cold: ingest(batch of Outputs) [if cold]
    Cold->>Cold: peers/upstream/version/CUSUM -> cold flags
    Cold-->>Filter: set_cold(series, flags, valid_until_ns, version)
    Sim->>Score: score(ground_truth, outputs, intervals)
    Score-->>CLI: detection rate, mean TTD, false-positive rate
```

A sample enters `Filter::observe`: it is hashed to a dense series slot (open-addressing; overflow past `max_series` is passed through flagged `unchecked`). Seven cheap checks set flag bits — delayed (arrival−event > max_lag), out_of_order (event or seq regression), infrequent (gap > interval×factor), corrupted (NaN / out of [min,max] / step > max_step), overflow (±Inf or counter decrease), too_rapid (per-series or global budget exceeded) — and, when cold is enabled and a valid cold entry exists, the cold-set mask (zeroed/corrupted/coordination/degradation) is OR-ed in. The per-series window count drives `ladder_target` up the spike ladder pass→dedup→summarise→sample; a higher rung opens an aggregate (run / summary / dropped) that later closes to one record with `suppressed` = absorbed count and the `summarised` flag, so output volume is bounded while hazard bits survive. The verdict's `confidence` is 255 minus the saturating penalty sum; `action` is pass/annotate/dedup/summarise/sample. `tick` closes expired aggregates and emits `missing` records for stale series; `flush` closes everything at end of stream.

Deviations from common patterns worth noting (factual): the hot path has **no dependencies and no per-sample allocation** — output goes to a caller `sink` closure, state is pre-allocated, and a golden test asserts `plausibility-core`'s `[dependencies]` is empty. Floats compare by bit pattern (all NaNs equal). The cold path is advisory only: it feeds flags back via `set_cold` with a validity deadline rather than blocking the hot path, and the hand-off ring drops oldest batches under pressure. The Go port is written to reproduce Rust verdicts byte-for-byte (differential-tested), and the OTel processor recovers from panics by passing data through flagged `unchecked` rather than dropping it. JSON and TOML parsers are hand-rolled (no serde/toml crates), consistent with the no-dependency constraint.
