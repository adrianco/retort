# Plausibility: hot path, simulator and Collector processor

A filter that attaches a confidence verdict to every telemetry sample, so controllers can
refuse data that does not make sense. The design is in `docs/` (PRFAQ, DESIGN, ADRs 1 to 16).
The implementation rules are in `SPEC.md`, which overrides the design where they differ.

## Layout

| Path | What it is |
| --- | --- |
| `SPEC.md` | Verdict format, flag bits, thresholds, hot-path rules, corpus format, scoring |
| `plausibility-core/` | Rust reference hot path. No dependencies. Seven checks, spike ladder, 16-byte verdict |
| `plausibility-sim/` | Deterministic simulator: scenarios, ground truth, scorer, golden corpus writer |
| `corpus/` | Golden corpus: `input.jsonl`, `expected.jsonl`, `ground_truth.jsonl` per scenario |
| `plausibility-ffi/` | C ABI over the Rust core: batch observe and tick, header in `include/plausibility.h` |
| `plausibility-memory/` | Cold path: micro-batch ring, threshold tables, hazards 2, 4 (cross-signal), 9, 10 (canaries and CUSUM). Topology uses `ruvector-graph` pinned at `36563ff` |
| `schemas/` | `control-contract.schema.json`, the ADR 13 control contract (schema only; the control filter is not built) |
| `go/core/` | Native Go port of the hot path, passes the golden corpus |
| `go/processor/` | OpenTelemetry Collector metrics processor (`plausibility`) wrapping `go/core` |

## Build

Requires Rust (stable, edition 2021) and Go 1.22 or later. The processor needs Go 1.24 and
the OpenTelemetry Collector modules listed in `go/processor/go.mod`.

```sh
cargo build --workspace --release   # includes plausibility-ffi (cdylib + staticlib)
(cd go/core && go build ./...)
(cd go/processor && go build ./...)
```

## Run the simulator

```sh
cargo run -p plausibility-sim -- list                 # the scenarios
cargo run -p plausibility-sim -- score                # scoreboard for all scenarios
cargo run -p plausibility-sim -- score too_rapid      # one scenario
cargo run -p plausibility-sim -- corpus corpus        # regenerate the golden corpus
cargo run -p plausibility-sim -- truth delayed        # ground truth for a scenario
cargo run -p plausibility-sim -- stream delayed       # input stream as JSON Lines
```

The scoreboard reports, per injected hazard, how many injections were detected, the mean
time to detect, and the false-positive rate on series with no active injection. Hazards 2,
9 and 10 are cold-path hazards (ADR 8). The hot path cannot detect them, and they are
reported as undetected rather than claimed.

## Run the tests

```sh
cargo test --workspace                 # core, simulator, FFI and cold-path tests,
                                       # no-allocation test, corpus reproducibility test
(cd go/core && go test ./...)          # Go port, including the golden corpus conformance test
(cd go/processor && go test ./...)     # Collector processor tests
```

The core benchmark is a release-mode example:

```sh
cargo run --release -p plausibility-core --example bench
```

## What is verified

- **Golden corpus (ADR 4).** The Go core reproduces all 9,235 records in `corpus/`
  bit-for-bit. Floats are compared by bit pattern. `go test` fails if any record in
  `expected.jsonl` is changed (checked by hand).
- **Corpus reproducibility.** `plausibility-sim` regenerates the checked-in corpus
  byte-for-byte (`plausibility-sim/tests/corpus_determinism.rs`).
- **Conservation.** Over 300 random streams, every observed sample is represented in exactly
  one output record (`plausibility-core/tests/properties.rs`).
- **No lost hazards.** Over 300 random streams, the ladder never drops a hazard flag the
  checks raise (`plausibility-core/tests/properties.rs`).
- **No allocation.** `observe` makes zero heap allocations after the series are created
  (`plausibility-core/tests/no_alloc.rs`).
- **Fail open.** A panic inside the processor passes the data point through marked
  `UNCHECKED` (`go/processor/processor_test.go`).

Latency (release build, Rust core, 100,000 series, this machine): p50 41 ns, p99 125 ns per
sample, timer overhead included. The Go port has not been benchmarked.

## Status against the milestones (DESIGN.md)

| Milestone | Status |
| --- | --- |
| 1. Specification and simulator | Done. `SPEC.md`, ten single-hazard scenarios and a clean run, ground truth, scorer, corpus |
| 2. Rust reference core | Done. Seven hot-path checks, four-rung ladder, 16-byte verdict, no dependencies |
| 3. Go Collector processor | Done for metrics. Go port passes the corpus. Processor unit-tested; not yet built into a Collector binary with `ocb` |
| 4. Visualisation (ADR 11) | Not started |
| 4. Lean model (ADR 9) | Not started. The corpus's expected output comes from the Rust core for now |
| 5. Cold path (ADRs 8, 10) | Done in-process. `plausibility-memory` consumes batches, publishes versioned tables, uses `ruvector-graph`. No gRPC; the other ruVector crates (prime-radiant, ruvector-core, mcp-gate) are not used yet |
| 6. State memory and canaries (ADR 14) | Canaries and two-sided CUSUM done. No state-memory embeddings |
| 7. Control contract and control filter (ADR 13) | Not started |
| 8. Model filter (ADR 15) | Not started |

## Choices and departures from the ADRs

- **Scenarios are code, not TOML** (ADR 12). This avoids a parser dependency. The scenario
  set is the same in spirit: ten single-hazard scenarios and a clean run.
- **Expected corpus output is produced by the Rust core**, not the Lean model (ADR 4). Until the
  Lean model exists, the Rust core is the tie-breaker. This makes the Go-versus-Rust check
  strong on the corpus, but it is not an independent oracle.
- **The corpus is checked in** (about 4 MB), not replaced by a SHA-256 manifest (ADR 4). The
  manifest tooling does not exist yet. The reproducibility test covers the same ground.
- **No differential random testing across Rust and Go yet** (ADR 4, layer 2). The property
  tests run in Rust only.
- **One threshold table for all series** in version 1. Per-series overrides are not built.
- **Confidence penalties and flag bits are the values in `SPEC.md`**, chosen here because the
  ADRs left them open.
- **The processor allocates** (string series keys per point). The zero-allocation claim applies
  to the core `observe`, not to the Collector processor.
- **Kani was not run and no Kani harnesses were written**, as the task required. Loom, Lean and
  differential testing are also not yet built.
- **Nothing was pushed, forked or opened as a pull request**, as the task required. The
  ruVector dependency (ADR 10) is not used yet, so the hot path has no ruVector link.
