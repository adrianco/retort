# Flow

```mermaid
sequenceDiagram
    CLI->>sim.rs: simulate(scenario)
    sim.rs->>rng.rs: seeded xoshiro256**
    sim.rs-->>CLI: SimOutput{input, truth}
    CLI->>jsonl.rs: run_stream(input)
    loop per sample
        jsonl.rs->>filter.rs: observe(sample, sink)
        filter.rs->>filter.rs: checks + ladder + timer-wheel arm
        filter.rs-->>jsonl.rs: Record{verdict}
    end
    jsonl.rs-->>CLI: Vec<Record>
    CLI->>score.rs: score(truth, records)
    score.rs-->>CLI: detection rate, FP rate, TTD
```

The dominant flow is corpus generation + scoring. `simulate()` builds a deterministic discrete-event stream of the three-zone payment model (a priority queue keyed by `(time, seq)`, an in-crate PRNG), applies injectors for the scenario's hazard, and emits both a JSON-Lines input stream and a ground-truth log. `run_stream()` feeds each line to `Filter::observe`/`tick`/`flush`, which runs the seven hot-path checks, maintains the spike ladder (pass→dedup→summarise→sample with exact suppression accounting), arms a timer wheel for staleness (`missing`), and emits a `Record` carrying a 16-byte `Verdict`. `score()` compares verdict flags against ground truth within `[start, end + grace]` to report per-hazard detection, time-to-detect and the false-positive rate.

Notable: the hot path allocates nothing after construction (proved by a counting-allocator test), uses integer arithmetic for all time/rate/count logic, and never sets cold-path flags (zeroed/coordination/degradation) — those are deferred to the milestone-4 cold path. Determinism is enforced end-to-end: `corpus verify` regenerates every scenario twice and checks SHA-256 stability, and conformance is field-by-field with f64 compared by bit pattern.
