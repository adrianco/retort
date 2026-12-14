# Lean model status

ADR 9 calls for a Lean 4 executable model and proofs. Kani is explicitly not used in this task. A full Lean executable differential oracle is not implemented yet; `plausibility-core` tests currently exercise the corresponding record, fail-open and flag invariants. Keep this gap visible rather than treating Rust tests as a proof.
