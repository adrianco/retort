# Lean model of the hot path (ADR 9)

`Plausibility.lean` models the pure decision functions of `SPEC.md` and proves
properties about them. Check it with `lean spec/lean/Plausibility.lean`
(Lean 4, no Mathlib). `lean --run spec/lean/Plausibility.lean` prints the
confidence table for every 12-bit flag word and the rung-target table; Rust
(`crates/plausibility-sim/tests/lean_model.rs`) and Go
(`go/core/lean_test.go`) are tested against that output.

## Proved

| Property | Theorem |
| --- | --- |
| Confidence is in 0..255; no flags → 255; MISSING → 0 | `confidence_le_255`, `confidence_zero`, `confidence_missing` |
| Confidence is monotone in its start value (flag soundness of the penalty fold) | `confidenceFrom_mono` |
| Rung target is monotone in the window count, bounded by 3, pass under budget | `rungTarget_mono`, `rungTarget_le_3`, `rungTarget_pass` |
| De-escalation: at most one rung per window, never upward | `deescalate_bound`, `deescalate_le` |
| Escalation is immediate and never lowers the rung | `escalate_ge` |
| Accounting: an aggregate of n absorbed samples has count n + 1 (record stands for `1 + suppressed`) | `absorb_all` |
| No hidden hazards: a flag of any absorbed sample is in the aggregate's flags | `absorb_keeps_flags` |

## Open (not yet proved; never removed from this list)

- **Full executable model.** The complete `observe` / `tick` / `flush` state
  machine (series table, EWMAs, staleness, value checks) is not yet in Lean.
  Until it is, `expected.jsonl` in the golden corpus is produced by the Rust
  reference and the Lean model only covers the tables above. ADR 4 requires
  Lean to produce `expected.jsonl`; that is the main gap.
- Determinism of the whole state machine (trivial for a pure Lean function
  once the model exists).
- Fail-open: every verdict carries `UNCHECKED` when the cold table is absent or
  expired (currently a property test in `crates/plausibility-sim/tests/properties.rs`).
- Summary exactness (`sum` is a single IEEE addition per sample; needs the
  executable model over `Float`).
- Flag completeness: each hazard condition of SPEC.md §5 sets its bit.
- Global accounting across window rolls, ladder transitions, ticks and flush
  (currently a property test over 3000 random streams per run).
