# Lean model of the hot path (R34, ADR 9)

Executable Lean 4 model of SPEC.md sections 1 to 10, transcribed from
`plausibility-core/src/lib.rs`. No Mathlib, no dependencies. Toolchain: Lean 4.37.0 (`lean-toolchain`).

## Build and run

    cd spec/lean
    lake build
    .lake/build/bin/plausmodel corpus/clean/input.jsonl      # path argument
    .lake/build/bin/plausmodel < corpus/clean/input.jsonl    # or stdin

Output is expected.jsonl format: serde_json key order, ryu shortest floats, `"NaN"`/`"+Inf"`/`"-Inf"`
strings, verdict as 32 lowercase hex digits (SPEC section 1).

    python3 -I spec/lean/scripts/compare_corpus.py [scenario ...]

Runs the model on each corpus scenario and compares with `expected.jsonl`: field by field,
f64 by bit pattern (all NaNs equal), plus byte identity and the SHA-256 in `corpus/manifest.tsv`.

## Files

- `Plausibility/Num.lean`: correctly rounded decimal to double (`parseNumber`), shortest round-trip
  double to decimal (`jsonFloat`, ryu layout). Pure `Nat` arithmetic, so no reliance on `Float.ofScientific`.
- `Plausibility/Json.lean`: minimal JSON reader for the corpus subset.
- `Plausibility/Model.lean`: the hot path (slots, checks, ladder, tick, drain).
- `Main.lean`: CLI (`plausmodel`).

## Status

- Byte-identical to the corpus as it stood at the start of R34 (manifest `expected_sha256`) on all 12
  scenarios. Record counts match.
- The corpus was regenerated during R34 with a cold-path change in `lib.rs` (`SeriesSpec::cold`,
  threshold tables, UNCHECKED for cold series without an installed table). `SPEC.md` does not describe
  it, so the model does not implement it. Against the regenerated corpus, no scenario matches yet.
  Next step: write the cold-path section into SPEC.md, then port it here.

## Open (not proved)

No proofs are included yet. The ADR 9 properties (accounting, fail-open, determinism, flag soundness
and completeness, no hidden hazards, summary exactness) remain open. The count accounting invariant
for the run merge is the first candidate.
