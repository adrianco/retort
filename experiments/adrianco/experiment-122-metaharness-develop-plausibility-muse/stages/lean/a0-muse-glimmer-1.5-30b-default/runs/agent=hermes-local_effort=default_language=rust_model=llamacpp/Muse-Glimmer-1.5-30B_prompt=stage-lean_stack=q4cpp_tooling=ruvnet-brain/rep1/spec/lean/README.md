# Lean model of the plausibility hot path (ADR 9, stage 3)

Executable Lean 4 model of `crates/plausibility-core` (verdict, config, sketch,
filter), compiled to a native executable used as the tie-breaker for the golden
corpus and differential tests. No third-party dependencies, no Mathlib.
Toolchain pinned to `leanprover/lean4:v4.37.1`.

## Build / run

```sh
cd spec/lean
lake build                                  # builds .lake/build/bin/plausibility-lean
.lake/build/bin/plausibility-lean <in.txt> <out.txt>
python3 spec/lean/compare.py [scenario ...]   # from repo root
lake env lean --run tests/run_tests.lean    # unit checks
```

## Intermediate format

Pipe-delimited, lossless. Floats are 16 lowercase hex digits of `Float.toBits`
(NaN / ±Inf / −0.0 round-trip bit-exactly); ints decimal; bools 0/1; missing
cold deadline is `-`.

Input lines:

```
TABLE|version|window_ns|global_budget|sample_keep|missing_factor|infrequent_factor|delayed_factor|lag_margin_ns|warmup|infreq_relearn|default_cfg|classes|members|series_cfgs|clusters|cold_valid_until|cold_flags
cfg := expected_interval_ns,lo_bits,hi_bits,type_min_bits,type_max_bits,monotonic,max_step_bits,budget
SAMPLE|series|seq|event_ns|arrival_ns|value_bits
TICK|now_ns
RETIRE|series
FLUSH
```

`classes`/`members`/`series_cfgs`/`clusters`/`cold_flags` are `;`-separated
`k=v` entries or `-`. (The design note listed 7 cfg fields; the model uses 8,
adding `max_step`, which the judge needs — omitting it would change behaviour.)

Output lines, one per emitted record:

```
record|series|first_seq|last_seq|first_event_ns|last_event_ns|first_arrival_ns|last_arrival_ns|value_bits|count|sum_bits|min_bits|max_bits|sketch|confidence|action|flags|suppressed|lag_ms|format_version|rung|threshold_version
```

`sketch` is `-` if empty, else `key:count` pairs ascending.

## Conversion

`convert.py` (stdlib only) converts corpus JSONL to the intermediate format.
Input-mode float parsing replicates serde_json 1.0.157 without
`float_roundtrip` (u64 significand, then multiply/divide by the POW10 table):
Python's correctly-rounded `float()` differs by 1 ulp from serde_json's parse
on ~20% of corpus values, and the golden corpus was produced by the Rust
parse, so the Lean exe must receive Rust-parsed bits. Expected-mode floats
use correctly-rounded parsing (expected decimals are ryu shortest forms,
which round-trip). `compare.py` builds the exe if missing, converts both
sides, runs the exe, and compares line-by-line exactly; it exits 0 with a
skip message if `corpus/` is absent.

## Assumptions

- Saturating `i64`/`u32`/`u64` arithmetic in Rust becomes plain `Int`/`Nat`
  arithmetic in Lean, except `lag_ms` and `suppressed` capped at `u32::MAX`
  as in Rust. Counts are far below saturation in the corpus.
- `Int /` in Lean 4 is floor division, matching Rust `>>` on `i64` (e.g.
  `(-1) / 8 = -1`) and `div_euclid` for window computation.
- `max_series = 72` (`TOTAL_SIGNALS * 4`); initial table is
  `default_table(0)`, as in `plausibility-sim/src/pipeline.rs`.
- No table validation in the model: `convert.py` supplies decoded fields
  with the SPEC §4 defaults, mirroring `dec_config`/`dec_params`.

## Proved

In `Plausibility/Verdict.lean` and `Plausibility/Filter.lean` (no `sorry`,
no `axiom`):

- `confidenceFor 0 = 255`, `confidenceFor MISSING = 0`,
  `confidenceFor SUMMARISED = 255`, and `confidenceFor f ≤ 255` for all `f`.
- `rungFor`: `count ≤ budget ⇒ 0`; `budget < count ≤ 4*budget ⇒ 1`;
  `4*budget < count ≤ 16*budget ⇒ 2`; `> 16*budget ⇒ 3`.
- `verdictFor` sets `SUMMARISED` iff `suppressed > 0` (assuming input flags
  do not already carry `SUMMARISED`, as in the filter).
- `lagMsOf` is nonneg, `lagMsOf 0 = 0`, and `lagMsOf n ≤ n / 1000000` for
  `n ≥ 0`.
- `Acc.add` increments `count` by exactly 1.
- Sketch `keyOf` examples (1.0, 0.0, −0.0) and hex round-trip examples.

## OPEN (not proved)

These ADR-9 properties are listed as open and are never removed:

- confidence monotonicity when adding a flag bit.
- Accounting (sum of `count` over non-missing records equals input samples).
- Fail-open behaviour (over-cap / expired cold results).
- Determinism of the full state machine.
- Flag soundness and completeness (every raised hazard reaches a record;
  no flag without a hazard).
- No hidden hazards.
- Summary exactness (count/sum/min/max/sketch of rung-2 records).
- Sketch total preservation under full-sketch bucket merging.
- Full filter behaviour beyond the differential corpus tests.
