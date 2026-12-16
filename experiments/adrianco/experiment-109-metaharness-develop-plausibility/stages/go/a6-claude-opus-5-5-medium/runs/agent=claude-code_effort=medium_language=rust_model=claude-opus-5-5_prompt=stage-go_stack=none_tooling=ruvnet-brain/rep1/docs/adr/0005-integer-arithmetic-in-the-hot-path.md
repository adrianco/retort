# 5. Integer arithmetic and comparison-only values in the hot path

Status: accepted · 10 December 2026

## Context

Proofs about floating point in Lean are hard, and floating-point results can differ between Go and Rust: Go may fuse `x*y + z` into an FMA on arm64, and `math.Log` in Go is not bit-identical to libm. The hot path must produce bit-identical verdicts in every implementation and be provable.

## Decision

- Times, intervals, rates, windows and counts are integers (`i64` nanoseconds, `u32` and `u64` counts). EWMAs use a power-of-two shift with floor division. Confidence is computed by saturating subtraction of integer penalties.
- Sample values remain IEEE binary64 but the checks only compare, classify and bit-compare them. The two value operations allowed are the subtraction in the `max_step` check and the summary `sum`, both single IEEE operations with no fusion, which are deterministic under IEEE 754.
- The summary sketch indexes buckets from the float's exponent and top mantissa bits instead of a logarithm (about 3 percent relative accuracy, as in DDSketch's bit-based mappings).
- The Lean model is parameterised over the value type with an ordering; proofs that do not depend on IEEE semantics (accounting, fail-open, flag soundness given comparisons) are proved generically, and the executable instance uses Lean's `Float`.

## Consequences

Verdicts are bit-identical across implementations and the key properties are provable. Thresholds on time are exact. The rate estimate is coarser than a floating-point EWMA, which is acceptable for plausibility. Go code must avoid expressions the compiler could fuse; the differential tests would catch it.
