# plausibility-from-docs

Rebuild [Plausibility](https://github.com/adrianco/plausibility) from its design
documents only, as of its **v0.1.0 release**. The agent's workspace is seeded with
`seed/docs/`:

- `docs/PRFAQ.md`
- `docs/DESIGN.md`
- `docs/adr/0001` to `0021`

Nothing else from the repository is provided: no code, no normative
`docs/spec/*.md`, no Lean model, no scenarios, no golden corpus, no
`ACCEPTANCE.md` or `STATUS.md`.

## Versions

| Task | Seed docs from | Results |
| --- | --- | --- |
| `plausibility-from-docs` (this) | `ff01167` (2026-12-17): the v0.1.0 tag (`9c34ea3`) plus its docs update. ADRs 1–21 | exp-114 onward |
| [`plausibility-prerelease`](../plausibility-prerelease/README.md) | `934dd72` (2026-12-10), before release. ADRs 1–16 | exp-106 to exp-113. They ran under this task's name, before the split |

The two are different tasks. The v0.1.0 docs add ADRs 17–21, including a change to
the hot path itself (ADR 20, template clusters). Do not pool their results.
Requirement coverage is also not comparable across them: 35 requirements before,
43 now.

## Source

PRFAQ.md and DESIGN.md are verbatim from `ff01167`, except for one reference fix
in the PRFAQ (the 16-byte record is "defined in ADR 0002", not in
`docs/spec/hot-path.md`). DESIGN.md has not changed since `934dd72`.

## What was removed from the ADRs, and why

The task tests whether a stack can turn design decisions into a system. The ADRs
as published also record **how the reference implementation was built and what it
measured**, which would hand the agent the answers it is meant to find. Every
decision is kept. The edits are the same in kind as in the pre-release task; ADRs
1–7, 9, 10, 13, 15 and 16 are byte-identical to the pre-release seed.

| ADR | Removed | Kept or replaced with |
| --- | --- | --- |
| 2 | Pointer to `docs/spec/hot-path.md` section 8 for the flag bits | One bit per hazard plus `UNCHECKED` and `SUMMARISED`; the assignment is the implementer's to fix and apply consistently |
| 4 | Amendment: file sizes, `scripts/golden.sh` / `plausibility-compare` names, "byte-identical on all 19 scenarios at revision 6", CI file path | The manifest decision itself (hash manifest, deterministic regeneration, verify and update, CI) |
| 4, 6, 9 | Links to `hot-path.md` sections 7 and 10 | Removed, or pointed at the Lean model |
| 8 | "As built" amendment: proto path, crate and tonic/prost versions, generator script, the measured gRPC vs in-process table, call counts | The gRPC decisions: unary `Batch`, ADR 4 JSON lines in protobuf bytes, Go client off by default with a bounded ring and fail-open, stream-time batching, one cold path per pipeline, drain gauges as OTLP gauges |
| 9 | Kani re-run amendment (87 harnesses, memory and time caps, what was and wasn't model-checked) | Nothing. The task prompt forbids Kani |
| 10 | Build-audit columns (version, builds yes/no, Rust toolchain), the `neural-trader-coherence` finding with its source line, four milestone amendments (M5 to M8): crate-by-crate results, detection scores, the `prime-radiant` deadlock workaround, "not used" verdicts with reasons, fork branch and revision pins | Crate → intended-use table; the rule that a crate is accepted only if it builds and meets its detection target; CUSUM drift behind a `Drift` trait, written locally if ruVector lacks a usable one |
| 11 | Script names, the clock-step figure for Apple silicon | Filter-overhead panel, confidence bar, incident-replay notes and export, readability rules |
| 12 | The count of incident scenarios and which were tuning vs held out; spec doc link | `source_url` and `[[note]]` fields; incident scenarios kept outside the golden manifest, with a held-out set |
| 13 | Amendment: WASM gate latency table and source findings about `TileZero`, receipts and `replay_decision` | The decision to measure the in-process Go gate (the agent must measure it) |
| 14 | Two amendments: CUSUM k/h tuning and its evidence; forecast bands dropped; the minimum-evidence rule; step vs drift rule; state memory measured as adding no detection | Original decision (canaries, CUSUM baselines, state memory, feedback); `ruvector-cusum` reference replaced by the `Drift` trait. The 16 December canary-rule pointer to ADR 19 is kept |
| 15 | M8 results amendment: per-call declared effects, energy thresholds, degradation prior, superseded-action rule, contract additions, scores | Original decision |
| 16 | Amendments listing opened upstream PRs and the fork; the fork owner's name; the 12 and 17 December PR status reports | Contribution policy. The task prompt forbids pushing, forking or opening PRs |
| 17 | Source file paths and reference type names (`closed_loop.rs`, `ClosedLoop`, `GraphTopology`, …), issue numbers, the results table (per-case detector, time to detect, side effects), findings with record counts, trace sizes, the original five-series topology sketch the build replaced | Every decision, with the "as built" corrections folded in: the eight-series topology, integer-hash noise, case 9 on the subject, case 10b, case 10 as a delivery-lag ramp, the stuck-at check, the trace patch format, the tests |
| 18 | File paths, false-positive counts before and after, promtool and STATUS.md notes | All seven decisions, the trade-offs (the ~200 s blind window, a declared-but-not-executed drain), the `max_step = +inf` amendment |
| 19 | The commit that caused the slow-leak discrepancy, every per-scenario and per-seed count, what was tried and left out, the incident names and counts in the amendments | The seven causes (described without numbers), the seven rules with their parameters, the three amendment rules (canary gap once, 200 ms log lag floor, 3-delivery path hold) |
| 20 | Hot-path spec section and revision numbers, acceptance criterion number, Lean theorem names, Kani harness details, file names and corpus counts | All six decisions; the Lean obligations stated without theorem names; the clusters-flood fixture and differential testing |
| 21 | Repo paths, the "implemented / tested on kind / v0.1.0 built" status, the first-release workflow-fix amendment, the GHCR privacy and push-approval notes | Gateway topology, two images, kustomize plus Helm values, draft releases, the kind end-to-end test, the `expected_interval` and topology consequences |

Known consequence: DESIGN.md still says CUSUM lives in `neural-trader-coherence`
(it doesn't). That is left as the original design claimed it; finding out is part
of the task, and ADR 10 tells the agent what to do if a crate falls short.

## Scoring

The task is far larger than one session can finish, so expect a pass rate near
zero. `REQUIREMENTS.json` pins 43 requirements. R1–R35 are the pre-release
checklist, unchanged, in milestone order (R1–R9 spec and simulator, R10–R22 Rust
core, R23–R26 Go and FFI, R27–R35 the rest). R36–R43 cover the v0.1.0 additions:
R36 is hot-path template clusters (ADR 20), then the basic simulation, stuck-at
check, drains and absent rules, the ADR 19 false-positive rules, gRPC, Kubernetes
packaging, and incident scenarios with the visualisation amendments. Requirement
coverage is the informative response.

## Staging a develop run

`retort metaharness develop` splits the task into stages, each judged only on
the requirements it is given. A requirement must go to a stage whose workspace
can satisfy its `how_to_verify`. Recommended staging, from exp-114:

| Stage | Requirements | Notes |
| --- | --- | --- |
| rust | R1–R22 | spec, simulator, Rust core |
| go | R23–R25, R36 | continues from rust. **R36 belongs here, not in rust**: its check needs the near-duplicate-flood fixture to pass in both Rust and Go, and the Go stage is the first that has both. The Go-stage agent adds the Rust side of ADR 20 as well |
| lean | R34 | continues from go |

exp-114 put R36 in the rust stage. Its judges disagreed: the first marked it
partial for a missing Go port that the stage was told not to build, and the
repair passed it with no Go code at all. Do not repeat that staging.
