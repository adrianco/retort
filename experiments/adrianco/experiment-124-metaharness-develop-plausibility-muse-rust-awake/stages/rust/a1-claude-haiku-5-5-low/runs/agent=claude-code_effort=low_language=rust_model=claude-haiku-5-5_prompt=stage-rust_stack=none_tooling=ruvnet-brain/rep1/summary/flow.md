# Flow

The dominant flow is golden-corpus generation: a TOML scenario is simulated, the hot path is run over the resulting stream, and inputs/outputs are hashed into the corpus.

```mermaid
sequenceDiagram
    CLI->>scenario.rs: load_file(scenario.toml)
    scenario.rs-->>CLI: Scenario (validated)
    CLI->>model.rs: simulate(&Scenario)
    model.rs->>rng.rs: xoshiro256** per series/injection/load
    model.rs->>hazards.rs: effect_for(injection)
    model.rs-->>CLI: Simulated{input, truth, actions, topology}
    CLI->>score.rs: run_filter(input)
    score.rs->>filter.rs: process_line() per line
    filter.rs-->>score.rs: Vec<Record> (verdicts)
    score.rs-->>CLI: expected.jsonl
    CLI->>corpus.rs: write 5 files + SHA-256 manifest
```

A scenario is parsed and validated from TOML, then `model::simulate` drives a deterministic discrete-event loop: a diurnal customer-load driver feeds three-zone API/payment/fraud series through an observability path (fixed per-hop lag), controllers log actions against the *true* model state, and active injections corrupt only the *observed* stream. Lines are scheduled into a `(time, order)` priority queue and drained in order. `score::run_filter` replays that stream through `Filter::process_line`, which routes each line to `observe`/`tick`/`publish`; `observe` fires staleness, does cluster lazy-retire, runs the seven integer checks, rolls the per-series and global spike-ladder windows, applies cold flags, and emits a value/dedup/summary/sample record. The scorer then computes per-hazard detection, false-positive rate and time-to-detect, and the corpus is written with pinned hashes that `verify` regenerates and diffs. Notable: the core crate carries no external dependencies (its own JSON parser), and all hot-path value math is integer except the documented `max_step` subtraction and summary sum.
