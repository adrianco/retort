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

## Executable model

`HotPath.lean` transcribes SPEC.md §6–§9 (per-series state, windows and
ladder, dedup/summary/sample aggregates, ticks, cold flags, cardinality cap,
i64 saturation) as a compiled program:

```sh
lake build                                   # -> .lake/build/bin/plausibility-lean
plausibility-sim lean-input input.jsonl | .lake/build/bin/plausibility-lean > out.txt
plausibility-sim lean-output out.txt > expected.jsonl
```

Floats cross the boundary as IEEE bit patterns. `scripts/lean_corpus.sh`
does this for every corpus scenario and for 300 random differential streams
and requires field-by-field identity with the checked-in `expected.jsonl`.

## Open (not yet proved; never removed from this list)

- No hidden hazards: the flags of every absorbed or dropped sample appear in
  the record that accounts for it (tested as a property in Rust and by the
  differential corpus, not proved).
- Summary exactness (count and IEEE sum) over the real aggregate.
- Fail-open: cardinality overflow always yields UNCHECKED.
- Completeness of each hot-path check with respect to its SPEC condition.
