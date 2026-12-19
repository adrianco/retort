SESSION SCOPE -- stage 3 of 3 (Lean). The Rust hot path, simulator, golden corpus and the Go port are already in this directory. In this session build the Lean 4 executable model of the hot path under `spec/lean` (ADR 9), used to generate the expected corpus output, with a script or test that compares the Lean model's output with the Rust verdicts. Lean 4 and lake are installed (elan). Keep the existing Rust and Go code building and their tests passing. Do NOT install or run Kani. Update README.md for the Lean part. No particular testing or development methodology is prescribed. Implement the task using whatever approach you judge best, and include tests that demonstrate the implementation meets the requirements.

## What earlier attempts at this stage missed

An independent judge checked these earlier attempts. Do not repeat their misses:
- [hermes-local:llamacpp/Qwen4-35B-A3B, this run] agent did not complete (Timeout after 5403s (hard wall))
