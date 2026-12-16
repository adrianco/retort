# SPEC.md and conformance

## SPEC.md — the single normative document

`SPEC.md` (format version 1) is the only specification; there is no external reference
code or corpus. It fills in details the ADRs leave open and records the chosen values
(flag bits, penalties, factors, defaults). Where SPEC.md and the Rust code disagree,
that disagreement is a bug (to be resolved by the Lean model once it exists; until then
SPEC wins). Section map:

1. hazards and flag bits
2. the verdict (wire record, enumerations, confidence penalties, other fields)
3. inputs (series ids, sample shape, entry points)
4. threshold tables (global defaults, per-series config, bounded state, cold validity)
5. `observe(sample)` — the ordered per-sample algorithm, aggregates, closing, sketch
6. `tick(now_ns)` — staleness, `(deadline, series id)` order
7. JSON Lines stream (input/output records, conformance comparison)
8. simulator, ground truth, scoring
9. golden corpus
10. the specific choices recorded here

### Default thresholds (SPEC.md 4)

Global: window 1 s, global_budget 100 000, sample_keep 10, missing_factor 3,
infrequent_factor 2, cold_mode disabled. Per-series default: gauge, expected_interval
10 s, bounds ±Inf, max_step +Inf (disabled), max_lag 2 s, max_skew 1 s. Effective
budget = configured value if > 0 else `clamp(2 × window/interval, 4, u32::MAX)`.

### Confidence penalties (SPEC.md 2.3), by bit

`[255, 128, 192, 192, 96, 32, 64, 64, 64, 64, 32, 0]` — so a missing record has
confidence 0, a delayed sample 191, a clean sample 255.

## Conformance: golden corpus + differential testing (ADR 4)

`scenarios/*.toml` define 11 scenarios (`00-clean`, `01-missing` …
`10-degradation`). `corpus/manifest.tsv` records, per scenario: name, seed, and
SHA-256 of the scenario file / `input.jsonl` / `expected.jsonl`, plus record counts and
the producer (`rust-reference` until the Lean model exists). The data files themselves
are git-ignored and regenerated with
`cargo run --release -p plausibility-sim -- corpus update --write`.

- `plausibility-sim corpus verify` regenerates every row twice, fails on any diff or
  hash change, then runs the reference hot path and compares field by field.
- The Go port is checked against the same corpus by `go/core/corpus_test.go`, which
  reads `corpus/<scenario>/input.jsonl` and compares its output to `expected.jsonl`
  field by field, **floats by bit pattern** (all NaNs equal), never as bytes. When the
  git-ignored data files are absent the test skips (and reports) each scenario.
- Records are always compared field by field in order (SPEC.md 7.3); the JSONL format
  writes NaN/±Inf as the strings `"NaN"`/`"+Inf"`/`"-Inf"` and ids/seq as decimal
  strings (they may exceed 2^53).

### Procedure for changing hot-path behaviour (README)

A change starts in `SPEC.md`, then the Rust code, then `plausibility-sim corpus
update`; the changed manifest rows are committed with it. The same change must be made
in `go/core` — `go test ./...` there fails until it is. This keeps the two
implementations provably identical.
