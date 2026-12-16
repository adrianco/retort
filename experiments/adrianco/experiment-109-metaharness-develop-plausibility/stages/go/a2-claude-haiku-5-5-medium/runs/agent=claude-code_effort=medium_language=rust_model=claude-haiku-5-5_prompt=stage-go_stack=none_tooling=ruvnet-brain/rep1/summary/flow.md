# Flow

The dominant flow is one telemetry sample passing through the hot path and producing a verdict record. The diagram shows `plausibility-sim run --scenario`, which exercises the full simulate → filter → score pipeline that wraps `Filter::observe`.

```mermaid
sequenceDiagram
    participant CLI as plausibility-sim run
    participant Sim as sim.rs:simulate
    participant Stream as jsonl.rs:run_stream
    participant Filter as core::Filter
    participant Score as score.rs:score
    CLI->>Sim: Scenario (TOML)
    Sim-->>CLI: SimOutput { input[], truth[] }
    CLI->>Stream: input[] (InputLine)
    loop each sample
        Stream->>Filter: observe(&Sample, sink)
        Filter->>Filter: lag / order / value / interval checks (hazards 3–8)
        Filter->>Filter: window + spike ladder (hazard 6), arm staleness deadline
        Filter-->>Stream: Record { verdict (16 bytes) }
    end
    Stream->>Filter: tick(now) / flush(sink)
    Filter-->>Stream: missing (hazard 1) + pending run/summary records
    Stream-->>CLI: Vec<Record>
    CLI->>Score: truth[], records[]
    Score-->>CLI: Score (per-injection detected?, fp_rate, report)
```

A scenario TOML is parsed into a `Scenario`, `simulate()` produces a deterministic input stream plus ground-truth injections, and `run_stream()` feeds each `Sample` to `Filter::observe`. `observe` checks lag/clock-skew (DELAYED/CORRUPTED), sequence/event ordering (OUT_OF_ORDER), value bounds and counter/gauge rules (OVERFLOW/CORRUPTED), inter-sample interval (INFREQUENT), and the per-window sample budget (TOO_RAPID), then advances the spike ladder (pass → dedup → summarise → sample) which collapses runs of samples into `run`/`summary` records or drops all but 1-in-N at the `sample` rung. Each sample arms a staleness deadline on a 1024-slot timer wheel; `tick` fires `missing` records (hazard 1) in (deadline, series-id) order and `flush` closes any pending aggregate. Every emitted `Record` carries a 16-byte `Verdict` whose confidence is 255 minus the summed penalties of set flags. The scorer then checks whether each injected hazard was detected and computes a false-positive rate.

The Go port (`go/core`) mirrors this exactly — `Filter.Observe/Tick/Flush` produce byte-identical verdicts, verified by `corpus_test.go`, `differential_test.go`, and the `compare` command. The OTel Collector processor (`go/processor`) is an alternate front end: `ConsumeMetrics` maps each OTLP number data point to a `Sample`, runs the same `core.Filter`, and writes the verdict back as `plausibility.*` data-point attributes, forwarding run/summary records and dropping sampled-out points.

Deviations from common patterns worth noting: all state is preallocated in `Filter::new` and `observe`/`tick`/`flush` never allocate per sample (ADR 10, enforced by `no_alloc.rs`); the hot path has zero external dependencies; Rust uses a timer-wheel for staleness while the Go port uses a binary heap (`heapUp`/`heapDown`/`popMin`) yet both sort fired deadlines identically; floating-point NaN is compared by bit pattern (`to_bits`) for run deduplication and record diffing; the processor fails open past `max_series` by emitting an `UNCHECKED`-flagged annotate verdict rather than dropping data.
