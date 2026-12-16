# Lean model of the hot path (ADR 9)

`spec/lean` is the executable Lean 4 model of the hot path in `SPEC.md` (sections 1 to 6),
with the machine-checked facts about it. The model is the tie-breaker between the prose
specification and the implementations: a disagreement is settled by what this model
computes, and a change of behaviour starts here.

It is also the producer of the golden corpus's `expected.jsonl` (ADR 4): its output is
byte-identical to the recorded files, and `corpus/manifest.tsv` names it as the producer.

## Layout

| file | what |
| --- | --- |
| `Plausibility/Num.lean` | exact decimal and binary64 conversions: correctly rounded parsing (`ratToFloat`) and Rust's `{:?}` float printing (`shortestDigits`, `rustDebugFloat`), in integer arithmetic only |
| `Plausibility/Json.lean` | JSON reader for the input stream; numbers keep their raw text so they are converted exactly |
| `Plausibility/Sketch.lean` | the 16-slot bit-indexed sketch (SPEC 5.4) |
| `Plausibility/Model.lean` | the hot path: `observe` (steps 1 to 6), `tick`, `flush`, aggregates, the timer order; one function per numbered SPEC step |
| `Plausibility/Format.lean` | record to JSON line, field order as SPEC 7.2 |
| `Plausibility/Stream.lean` | input line parsing and the stream runner (`run_stream` of the Rust reference) |
| `Plausibility/Proofs.lean` | the theorems listed below |
| `Main.lean` | the executable `plausibility-lean` |
| `scripts/generate-corpus.sh` | regenerate and check every corpus row with the model |

## Build and run

Lean 4 is installed with elan; `lean-toolchain` pins `v4.37.0`. No dependencies beyond the
Lean standard library (`Std.HashMap`).

```sh
cd spec/lean
lake build                                              # builds the library and the executable

.lake/build/bin/plausibility-lean filter ../../corpus/00-clean/input.jsonl > out.jsonl
.lake/build/bin/plausibility-lean filter-many <in_dir> <out_dir>   # every *.jsonl, one process

./scripts/generate-corpus.sh          # from anywhere: reproduce every manifest hash with the model
./scripts/generate-corpus.sh --write  # also rewrite corpus/<scenario>/expected.jsonl
```

## Tests

The comparison with the Rust reference is a Rust integration test, so `cargo test` runs it
(it builds the Lean executable with `lake build`; without `lake` on the PATH it says so and
passes without comparing):

```sh
cargo test -p plausibility-sim --test lean_model -- --nocapture
PLAUSIBILITY_LEAN_STREAMS=5000 PLAUSIBILITY_LEAN_SEED=7 \
  cargo test -p plausibility-sim --test lean_model random -- --nocapture   # a bigger sweep
```

* `corpus_matches_lean_model`: for each of the eleven recorded scenarios the executable's
  output equals `expected.jsonl` byte for byte, and so does the in-process Rust reference.
* `random_streams_match_lean_model`: random edge-case streams are generated in Rust (window
  boundaries, counter wraps, NaN, ±Inf, −0, sequence gaps, duplicates and values near
  `u64::MAX`, bursts through every rung, the cardinality cap, cold-path expiry, table swaps,
  backwards ticks, skew and lag extremes, ids above 2^53). Each stream is judged by the Rust
  reference and by `filter-many`; every output line must be identical.

Run on the development machine: 4 500 random streams (seeds 1 to 3, 1 500 each), about
2.5 M records, identical, along with the corpus.

## What the model does and does not check

* Bytes, not just fields. The Rust tests compare fields by bit pattern (ADR 4); the Lean
  comparison is stricter because the output is the same text. Equal text implies equal
  fields.
* Floats are exact. Input decimals are rounded once, to nearest, from the exact rational
  value (as Rust's `f64::from_str`); printing is shortest round-trip with the closest
  candidate, and an exact tie goes up, as Rust's printer does. A tie was found by the random
  test, and the rule is recorded in `SPEC.md` section 10.

## Proofs

Proved in `Plausibility/Proofs.lean` (no `sorry`, no axioms beyond the standard ones):

| theorem | fact |
| --- | --- |
| `confidence_le_255` | confidence never exceeds 255, for any flags and penalty table (SPEC 2.3) |
| `confidence_clean_default` | with the default table a clean verdict has confidence 255 |
| `confidence_missing_default` | with the default table a `missing` record (bit 0) has confidence 0 |
| `targetRung_monotone` | the target rung never decreases as the window count grows (SPEC 5 step 3.5) |
| `lagMs_nonpos` | a non-positive lag gives `lag_ms` 0 (SPEC 2.4) |
| `flags_in_range` | the summarised bit is below 2^12, the reserved bits stay clear (SPEC 1) |

Open (ADR 9 lists these; none is proved yet and none is removed from this list):

* **Accounting**: `Σ (1 + suppressed)` over the records of a stream equals the number of
  samples observed, for `sample`, `run`, `summary` records; `missing` weighs 0 (SPEC 2.4).
* **Fail-open**: beyond `max_series` every sample yields exactly one `UNCHECKED` record,
  and no state changes (SPEC 4.3).
* **Determinism**: the output is a function of the input text alone. True by construction
  (the model is pure, and the state monad has no other input), but not yet stated as a
  theorem.
* **Flag soundness and completeness**: each hazard flag is set exactly when its SPEC 5 rule
  holds (flags for the hot path never include the cold bits 1, 8, 9).
* **No hidden hazards**: a sample with a hot-path hazard is reported on a record whose
  verdict carries that flag, or on a summary whose flags include it (SPEC 5.2).
* **Summary exactness**: an aggregate's `count`, `min`, `max` and `sum` are the values
  of its members, with `sum` the left-to-right IEEE sum.
* **Confidence is a function of flags**: records with equal flags have equal confidence
  (true by definition; the penalty table is part of the threshold table).

## Divergences from the prose

None found by the comparisons. Two points where `SPEC.md` leaves the detail open, and the
model follows the Rust reference, are recorded in `SPEC.md` section 10: the sketch of an
over-cap record is empty, and a tick is ignored when it falls in an earlier 100 ms wheel
bucket than the previous tick (the wheel's firing order is otherwise as SPEC 6).
