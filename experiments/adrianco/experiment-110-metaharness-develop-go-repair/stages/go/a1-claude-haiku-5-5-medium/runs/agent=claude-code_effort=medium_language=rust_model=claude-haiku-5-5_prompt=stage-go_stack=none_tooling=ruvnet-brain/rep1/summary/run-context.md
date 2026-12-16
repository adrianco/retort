# Run context

This directory is not a standalone project — it is one replicate of a **retort**
experiment: the playpen a coding stack produced while attempting a task stage. The
summary above describes the code the agent left behind, not the harness.

## Stack under test (`stack.json`, `_meta.json`)

| field | value |
| --- | --- |
| experiment | experiment-110-metaharness-develop-go-repair |
| stage | `go` (cell `a1-claude-haiku-5-5-medium`) |
| agent | claude-code |
| model | claude-haiku-5-5 |
| effort | medium |
| prompt | `stage-go` (continue an existing build: do the Go port) |
| language factor | rust |
| stack / tooling | none / `ruvnet-brain` (MCP) |
| replicate | 1 |
| succeeded | true |

`_effective_stack.json` records the effective Hermes settings (preset `none`, model
`mlx-community--Qwen3-Coder-Next-4bit` context 262144, max_turns 400,
verify_on_stop false, protected_instruction_files true). Note the `stack.json` `model`
(claude-haiku-5-5) and the Hermes model field differ — the run config's `model` is the
authoritative identity of the agent model.

## Scores (`scores.json`)

| metric | value |
| --- | --- |
| code_quality | 0.833 |
| token_efficiency | 0.097 |
| test_coverage | 1.000 |
| defect_rate | 0.975 |
| maintainability | 0.435 |
| idiomatic | 0.000 |

(These are the harness's own per-run metrics; `idiomatic` 0.0 corresponds to the
present `.idiomatic_cache.json`. Interpretation of the scores belongs to the experiment
write-up, not this summary.)

## Task framing (`TASK.md`)

A continue-an-existing-build: milestones 1–3 were already present; this stage's job was
the native Go port. Constraints applied: hot path must not depend on ruVector; Rust and
Go hot paths must produce identical verdicts; no pushing/forking/PRs; Kani
model-checking forbidden (other ADR-9 verification allowed); write tests and a README.
