# Plausibility

A per-sample confidence verdict for observability data (see `docs/`). This repository currently holds
milestones 1 and 2: the specification, the deterministic simulator with scorer and golden corpus, and the
Rust reference hot path. The Go port, FFI, cold path and Lean model come later.

* `SPEC.md`: verdict format, flag bits, penalties, the seven checks, the spike ladder, bounded state, scoring.
* `plausibility-core/`: the hot path. **No dependencies** (ADR 10), no unsafe code, no allocation after construction.
* `plausibility-sim/`: simulator, JSON Lines codecs, scorer and corpus tooling (uses `serde_json` and `sha2`).
* `scenarios/`: ten single-hazard scenarios (`h01`..`h10`), a spike-ladder scenario and a clean run.
* `corpus/manifest.tsv`: SHA-256 manifest of the golden corpus (generated files are git-ignored).

ruVector is not used in this stage: it is a cold-path dependency (ADR 10) and the hot path must not depend on it.

## Build

    cargo build --release

## Run the simulator

    # generate, run the Rust core, and print the score (detection, false positives, time to detect)
    cargo run --release -p plausibility-sim -- sim scenarios/h01-missing.toml out/h01

    # the individual steps
    plausibility-sim gen   scenarios/h08-delayed.toml out/h08      # input.jsonl + ground_truth.jsonl
    plausibility-sim run   out/h08/input.jsonl out/h08/expected.jsonl
    plausibility-sim score out/h08/ground_truth.jsonl out/h08/expected.jsonl

Hazards 2 (zeroed), 9 (coordination) and 10 (degradation) need the cold path; their scores report
`hot_path: false` and zero detections in this stage.

## Golden corpus

    plausibility-sim corpus update    # regenerate corpus/<scenario>/{input,expected,ground_truth}.jsonl and the manifest
    plausibility-sim corpus verify    # fail if any hash changed or generation is not deterministic

`expected.jsonl` is produced by the Rust reference until the Lean model exists (see SPEC.md section 11).
The Go port must reproduce `corpus/<scenario>/expected.jsonl` field by field from `input.jsonl`.

## Test and benchmark

    cargo test                       # unit, property, no-allocation, simulator, scorer and corpus tests
    cargo bench -p plausibility-core # latency benchmark (series=100 / 10k / 100k)

Reference numbers on an Apple-silicon laptop: about 20-30 ns per sample bulk, per-call p50 ~40 ns and
p99 ~85-125 ns (timer overhead included), against the ~1 us budget.

## Using the core

    let mut f = Filter::new(max_series, ThresholdTable::new(1));
    f.observe(&sample, &mut |r: &Record| { /* r.verdict.to_bytes() is the 16-byte verdict */ });
    f.tick(now_ns, &mut sink);   // on a timer: staleness and window closing
    f.flush(&mut sink);          // end of stream

Not yet done in the core: the atomic-pointer table swap and epoch reclamation (ADR 8; `swap_table` is a plain
`&mut self` swap for now) and the loom tests that go with it.
