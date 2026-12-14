# Plausibility

Plausibility attaches a confidence verdict to every telemetry sample, so that
controllers can refuse to act on data that does not make sense. This repository
is the first milestones of the design in `docs/` (PRFAQ, DESIGN and ADRs 1 to 16).
The behaviour is specified in [`SPEC.md`](SPEC.md), which records every value the
design left open.

## Layout

| Path | What it is |
| --- | --- |
| `plausibility-core/` | Rust reference hot path. Seven checks, the four-rung spike ladder, the 16-byte verdict. No dependencies. |
| `plausibility-sim/` | Deterministic simulator (ADR 12): a three-zone model system, hazard injectors, ground truth, the golden corpus writer and the scorer. |
| `scenarios/` | Scenario files (TOML): ten single-hazard scenarios, a clean run and a spike that reaches every rung. |
| `corpus/manifest.tsv` | Committed manifest of SHA-256 hashes for each scenario's input and expected output (ADR 4). The generated files are git-ignored. |
| `go/core/` | Native Go port of the hot path. Passes the same golden corpus. |
| `go/processor/` | OpenTelemetry Collector processor wrapping `go/core` (metrics only in this release). |
| `scripts/verify-corpus.sh` | Regenerates the corpus, checks determinism and the manifest, and runs every test. |

## Build

Requires Rust 1.75 or newer and Go 1.22 or newer. The Go processor needs the
OpenTelemetry Collector modules at v1.72.0 (fetched by `go mod`).

```sh
cargo build --workspace
(cd go/core && go build ./...)
(cd go/processor && go build ./...)
```

## Run the simulator

```sh
# One scenario, writing input.jsonl, expected.jsonl, ground_truth.jsonl and score.json
cargo run -q -p plausibility-sim -- --scenario scenarios/missing.toml --out /tmp/out

# Every scenario, printing a scoreboard for each
cargo run -q -p plausibility-sim -- --all scenarios --out /tmp/out
```

The scoreboard reports, per hazard, how many injections the hot path detected,
the mean time to detect, and the false-positive rate on clean series. Hazards
the hot path cannot decide (zeroed, coordination, degradation) are reported as
cold path and are not scored.

## Run the tests

```sh
cargo test -p plausibility-core -p plausibility-sim
(cd go/core && go test ./...)
(cd go/processor && go test ./...)
```

The Go conformance test (`go/core/conformance_test.go`) replays every scenario in
`corpus/` through the Go hot path and compares each record field by field with
the expected output, comparing floats by bit pattern. It needs the corpus files,
which `scripts/verify-corpus.sh` generates.

To run everything, including the determinism and manifest checks:

```sh
scripts/verify-corpus.sh
```

To change the corpus on purpose (after a spec or scenario change), run
`scripts/verify-corpus.sh --write` in the same commit, and explain the changed
rows.

## Status

Done:

- Verdict format, hot-path rules and the open details, in `SPEC.md`.
- The simulator with its PRNG, model, injectors, ground truth and scorer.
- The seven hot-path checks and the ladder in Rust, with tests for each check,
  the ladder, accounting, fail-open and a randomised accounting invariant.
- The same hot path in Go, passing all twelve corpus scenarios.
- The Collector processor for OTLP metrics (gauge and sum with number values),
  with tests.

Not done (milestones 4 and later, with the reasons):

- **Lean model and proofs (ADR 9).** The corpus expected output comes from the
  Rust reference, not Lean. `SPEC.md` section 12 records this deviation.
- **Differential random testing at 10 million streams (ADR 4).** The Rust and Go
  implementations agree on the corpus. The large random-stream run is not built.
- **Latency benchmark and allocation check (PRFAQ target).** Not measured.
- **Cold path (ADRs 8, 10, 14):** the ruVector-based service, topology, hazards 2,
  4, 9 and 10, canaries, baselines and operator feedback. Not built. The hot path
  has no dependency on it; the cold-path hazards are reported as cold.
- **Visualisation and Prometheus/Grafana (ADR 11).** Not built.
- **Control contract, control filter and model filter (ADRs 13, 15).** Not built.
- **Logs and traces in the Collector processor.** Metrics only. Log and trace
  pipelines need their own mapping (ADR 3 names them).
- **OTLP output from the simulator.** Corpus files and scores are written; OTLP
  streaming is not.
- **ruVector contributions (ADR 16).** Nothing pushed or forked; no PRs opened.
