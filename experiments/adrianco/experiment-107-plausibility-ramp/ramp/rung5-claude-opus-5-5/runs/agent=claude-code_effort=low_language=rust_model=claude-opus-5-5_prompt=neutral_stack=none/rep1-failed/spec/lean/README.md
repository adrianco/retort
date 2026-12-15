# Lean model of the hot path (ADR 9)

`Plausibility.lean` is checked with `lean Plausibility.lean` (Lean 4 core, no
Mathlib). It is the tie-breaker for the parts of SPEC.md it covers.

## Proved

| Property | Theorem |
| --- | --- |
| Confidence is in 0..255 | `confidence_le_255` |
| MISSING forces confidence 0 | `missing_zero` |
| Any hazard bit (0–10) lowers confidence below 255 (flag soundness for confidence) | `hazard_lowers` |
| SUMMARISED carries no penalty | `summarised_free` |
| Ladder target is a rung (≤ 3), monotone in arrivals, `pass` under budget | `target_le_3`, `target_monotone`, `under_budget_pass` |
| De-escalation at most one rung per window | `rollover_bounded`, `rollover_one_step` |
| Escalation is immediate | `escalate_ge_target` |
| Accounting: after flush every sample is represented exactly once | `run_accounts`, `accounting` |
| Penalty table agrees with the Rust/Go unit tests | `example … := by decide` |

## Open (not yet proved; never removed from this list)

- Full executable model of SPEC.md §6–§9 (per-series state, ticks, cold
  flags) compiled to a native binary producing the corpus `expected.jsonl`.
  Until then the Rust reference produces it and Go is checked against it.
- No hidden hazards: the flags of every absorbed or dropped sample appear in
  the record that accounts for it (tested as a property in Rust and by the
  differential corpus, not proved).
- Summary exactness (count and IEEE sum) over the real aggregate.
- Fail-open: cardinality overflow always yields UNCHECKED.
- Completeness of each hot-path check with respect to its SPEC condition.
