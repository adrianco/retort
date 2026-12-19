# Lean model of the hot path (ADR 9)

`spec/lean` is an executable Lean 4 model of the hot path in SPEC.md section 5. It is the
tie-breaker between the prose specification and the implementations: a change to behaviour starts
here. It reads the JSON Lines input stream (SPEC.md section 7), runs the model, and writes the
output records, so it can be compared with the Rust reference record by record.

Lean 4 v4.37.1 (`lean-toolchain`), built with lake. It depends on nothing outside the Lean
standard library (no Mathlib, no Batteries).

## Layout

| File | Model of |
| --- | --- |
| `PlausLean/Sketch.lean` | `sketch.rs`: bucket keys from the bits, capacity 8, collapse to the nearest key |
| `PlausLean/Core.lean` | `verdict.rs` and the saturating i64 helpers: flags, penalties, confidence, the 16-byte verdict, the output record |
| `PlausLean/Config.lean` | `config.rs`: engine and series configuration, validation, the staleness gap |
| `PlausLean/Table.lean` | `table.rs`: threshold tables, cluster representatives, one resolved entry per mentioned id |
| `PlausLean/Hot.lean` | `filter.rs`: `observe`, `tick`, `retire`, `flush`; the checks, the staleness, the ladder, runs, summaries and carry |
| `PlausLean/Json.lean` | a JSON reader, and a correctly rounded decimal-to-binary64 conversion |
| `PlausLean/Codec.lean` | the SPEC section 7 decoding of input lines and encoding of output records |
| `Main.lean` | the executable `plausibility-lean` (mirrors `plausibility-sim`'s `runner.rs`) |
| `PlausLean/Proofs.lean` | proved theorems (below) |
| `PlausLean/Tests.lean` | compile-time tests: `#guard` checks of the verdict bytes, penalties, ladder, decimal rounding, JSON, sketch, and a small stream |
| `scripts/check_corpus.py` | compares the model with the golden corpus |

The model is a pure state machine. `observe` returns the new filter state and the records it emits,
in emission order. Two details of the Rust code are not modelled because they change no output: the
`min_deadline` gate on the staleness scan (it is kept at or below every live deadline, so scanning every
series fires the same deadlines in the same order), and slot identity (records are emitted in series-id
or deadline order, so only the number of live series matters, for the capacity cap).

## Build and run

```sh
cd spec/lean
lake build                              # the model, the proofs and the compile-time tests
lake exe plausibility-lean < ../../corpus/clean/input.jsonl > /tmp/clean.lean.jsonl
```

`lake build` fails if a theorem does not check or a `#guard` test evaluates to false.

## Compare with the Rust reference

From the repository root, after `cargo run -q -p plausibility-sim -- corpus update`:

```sh
python3 -I spec/lean/scripts/check_corpus.py              # builds the model, then compares every scenario
python3 -I spec/lean/scripts/check_corpus.py --no-build --only h01-missing
```

For each `corpus/<scenario>/input.jsonl` the script runs the Lean executable and compares its records
with the Rust `expected.jsonl`: kind, series, sequence numbers, times, the bit pattern of `value`, `min`,
`max` and `sum`, the verdict fields, the sketch of runs and summaries, and the 16 wire bytes. Floats are
compared bit for bit. The Lean executable writes each float as `0x` and the 16 hex digits of its IEEE
bit pattern (NaN as `"NaN"`); the script reads the Rust decimal text back to binary64 with Python's
correctly rounded `float`. It exits 1 on any difference.

Current result: all 12 scenarios of the golden corpus agree, 61 353 records.

A check that the comparison is strict: changing one verdict's confidence in a copy of the expected
output makes the script report the record and the field, and exit 1.

## Output format

The records follow SPEC.md section 7 with one difference, so that no float formatting is needed in
Lean: each of `value`, `min`, `max` and `sum` is a JSON string holding the bit pattern, for example
`"0x40788bb197d7f37d"`, or `"NaN"`. The other fields, including `sketch` and `wire`, are as SPEC section 7.

## Proved (`PlausLean/Proofs.lean`)

- `wire_length`: a verdict's wire form is 16 bytes.
- `confidence_none`, `confidence_le_255`: no flags give 255; confidence never exceeds 255.
- `target_le_three`, `target_mono`: the ladder target is in 0..3 and never decreases as the window count grows.
- `lagMs_le`: `lag_ms` fits its field.
- `satSub_in_range`: saturating i64 subtraction stays in range.
- `pushSample_clears_carry`: emitting a sample absorbs the whole carry (SPEC 5.5).
- `pushSample_counts_carry`: the absorbing record counts `1 + carry` samples.

## Open (ADR 9 properties not yet proved)

These are stated in ADR 9 and are not proved here. They stay open until they are proved; they are
checked in the meantime by the corpus comparison and by the property tests of `plausibility-core`.

- Accounting over whole streams: for each effective series, the sum of `1 + suppressed` over its
  non-missing records equals its accepted samples (SPEC 5.5). Only the per-record steps are proved.
- Fail-open over arbitrary streams: a full table passes samples with `UNCHECKED` and keeps no state.
- Determinism of the Rust implementation against the model: the model is pure, so this is by construction;
  equality with Rust is checked on the corpus, not proved.
- Flag soundness and completeness (every hazard of DESIGN.md is set exactly when it occurs) and no hidden
  hazards under aggregation (every hazard flag of an aggregated sample appears in its run or summary).
- Summary exactness: `count`, `sum` (single IEEE additions), `min`, `max` and the sketch of a summary
  describe exactly the samples it stands for.
- Staleness: a `missing` record is emitted once per deadline, in `(deadline, id)` order, and no deadline
  fires before it is due.

## Known differences and limits

- SPEC.md section 2 printed the cold mask as `0x0304`. The Rust reference, which is the tie-breaker, uses
  `ZEROED|CORRUPT|COORDINATION|DEGRADATION` = `0x030A`, and so does this model. SPEC.md is corrected.
- Subnormal decimal inputs are rounded by scaling a 53-bit integer, so a result in the subnormal range can
  differ from a correctly rounded one. The golden corpus has no subnormal input. A test for them would be
  needed before relying on the model for such values.
- `min` and `max` on a tie keep the first operand. Rust's `f64::min` is unspecified for `-0.0` and `0.0`
  (the Go port notes the same, in `go/core`). The corpus comparison agrees bit for bit, so no tie in the
  corpus exposes a difference; a stream that does could.
- The model is not a proof that the Rust code is correct. It is a second, independent implementation of the
  same specification, checked for agreement on the corpus.
- Kani is not used (TASK.md). The Lean model is the only formal artefact in this stage.
