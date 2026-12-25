SESSION SCOPE -- stage 1 of 3 (Rust). In this session build ONLY milestones 1 and 2 of TASK.md: SPEC.md, the deterministic simulator with the ten single-hazard scenarios, ground truth and scorer, the JSON Lines input stream, the golden corpus, and the Rust `plausibility-core` hot path (all seven checks, the spike ladder, template clusters (ADR 20), the 16-byte verdict, bounded state, threshold tables) with its tests and a latency benchmark. Do NOT start the Go port, the FFI crate, the Lean model or anything in milestone 4: later sessions build on your work. Leave a README.md that says how to build, run the simulator and run the tests. No particular testing or development methodology is prescribed. Implement the task using whatever approach you judge best, and include tests that demonstrate the implementation meets the requirements.

## What earlier attempts at this stage missed

An independent judge checked these earlier attempts. Do not repeat their misses:
- [claude-code:claude-haiku-5-5@low, this run] no judge findings
- [hermes-local:llamacpp/Muse-Glimmer-1.5-30B, this run] agent did not complete (agent exited 130 with no stderr; stdout ends: Operation interrupted: waiting for model response (1333.2s elapsed).)
