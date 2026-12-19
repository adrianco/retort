# plausibility-prerelease

> **Frozen 2026-12-17.** This is the pre-release version of the task, seeded from
> plausibility @ `934dd72` (2026-12-10), before v0.1.0. Experiments 106–113 ran on it
> (as `bundled://plausibility-from-docs`, the name it had then); their results are
> labelled *plausibility-prerelease*. New experiments use
> [`plausibility-from-docs`](../plausibility-from-docs/README.md), seeded from the
> v0.1.0 release docs (PRFAQ, DESIGN.md, ADRs 1–21).

Rebuild [Plausibility](https://github.com/adrianco/plausibility) from its design
documents only. The agent's workspace is seeded with `seed/docs/`:

- `docs/PRFAQ.md`
- `docs/DESIGN.md`
- `docs/adr/0001` to `0016`

Nothing else from the repository is provided: no code, no normative
`docs/spec/*.md`, no Lean model, no scenarios, no golden corpus, no
`ACCEPTANCE.md` or `STATUS.md`.

## Source

Copied from `adrianco/plausibility` at `934dd72` (2026-12-10). PRFAQ.md and
DESIGN.md are verbatim, except for one reference fix in the PRFAQ.

## What was removed from the ADRs, and why

The task tests whether a stack can turn design decisions into a system. The
ADRs as published also record **how the reference implementation was built and
what it measured**, which would hand the agent the answers it is meant to find.
Every decision is kept. Removed:

| ADR | Removed | Kept or replaced with |
| --- | --- | --- |
| 2 | Pointer to `docs/spec/hot-path.md` section 8 for the flag bits | One bit per hazard plus `UNCHECKED` and `SUMMARISED`; the assignment is the implementer's to fix and apply consistently |
| 4 | Amendment: file sizes, `scripts/golden.sh` / `plausibility-compare` names, "byte-identical on all 19 scenarios at revision 6", CI file path | The manifest decision itself (hash manifest, deterministic regeneration, verify and update, CI) |
| 4, 6, 9 | Links to `hot-path.md` sections 7 and 10 | Removed, or pointed at the Lean model |
| 10 | Build-audit columns (version, builds yes/no, Rust toolchain), the `neural-trader-coherence` finding with its source line, four milestone amendments (M5 to M8): crate-by-crate results, detection scores, the `prime-radiant` deadlock workaround, "not used" verdicts with reasons, fork branch and revision pins | Crate → intended-use table; the rule that a crate is accepted only if it builds and meets its detection target; CUSUM drift behind a `Drift` trait, written locally if ruVector lacks a usable one |
| 13 | Amendment: WASM gate latency table and source findings about `TileZero`, receipts and `replay_decision` | The decision to measure the in-process Go gate (the agent must measure it) |
| 14 | Two amendments: CUSUM k/h tuning and its evidence; forecast bands dropped; the minimum-evidence rule; step vs drift rule; state memory measured as adding no detection | Original decision (canaries, CUSUM baselines, state memory, feedback); `ruvector-cusum` reference replaced by the `Drift` trait |
| 15 | M8 results amendment: per-call declared effects, energy thresholds, degradation prior, superseded-action rule, contract additions, scores | Original decision |
| 16 | Amendments listing opened upstream PRs and the fork; the fork owner's name | Contribution policy. The task prompt forbids pushing, forking or opening PRs |

Known consequence: DESIGN.md still says CUSUM lives in `neural-trader-coherence`
(it doesn't). That is left as the original design claimed it; finding out is part
of the task, and ADR 10 tells the agent what to do if a crate falls short.

## Scoring

The task is far larger than one session can finish, so expect a pass rate near
zero. `REQUIREMENTS.json` pins 35 requirements in milestone order (R1–R9 spec and
simulator, R10–R22 Rust core, R23–R26 Go and FFI, R27–R35 the rest), and
requirement coverage is the informative response.
