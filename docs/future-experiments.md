# Future experiments — prioritized queue

**This file holds only what has NOT been run yet.** The moment an experiment finishes — or a model
candidate is rejected — its write-up moves to [`past-experiments.md`](past-experiments.md) (in
increasing experiment order) and its entry is **deleted from here**, not left behind marked DONE.
A queue that accumulates finished work stops being a queue; this file had grown to 570 lines of
which two thirds were already-completed experiments.

For what has already been measured, read [`past-experiments.md`](past-experiments.md) (28 write-ups)
or the living results in [`optimal-blog.md`](../optimal-blog.md).

**Workflow (CLAUDE.md):** before launching any experiment, write its plan / hypothesis here and
push; verify every tuning parameter takes effect with a smoke test first; after it lands, run
`retort recover` + `retort aggregate`, update the blogs, and move the entry to past-experiments.

**Current best local stack:** Qwen3-Coder-Next 80B via Hermes + oMLX at `context_threshold: 0.9`
("full context") — Python/Go/TypeScript all 1.00, Rust 0.33 (near-misses → cloud), niche languages
~0.00, hard task 0/6 (config-invariant). The 35B is the faster Python/Go alternative (0.85). **New
(exp-64–69):** for the 30B, use the `4bit-DWQ` build — a plain 4-bit stalls in 80% of agent runs,
DWQ in 0%, at the same 16 GB. See [optimal-blog.md](../optimal-blog.md).

---

## Toolchain update 2026-11-06 (macOS 27.2) — what every later run is on

**macOS 27.2 broke git silently.** After the OS upgrade, every `git` call failed with "You have not
agreed to the Xcode license agreements" until `sudo xcodebuild -license accept` was run (done 2026-11-06).
The daily scan commits its candidates with git, so it **stopped from 2026-10-21 to 2026-11-06 with no
alert**. A failed commit looked like a quiet day. **After any macOS or Xcode update, run `git status` in
this repo before trusting the scan or launching a run.** The Claude CLI login also expired in this window.
It now comes from `CLAUDE_CODE_OAUTH_TOKEN` (a `claude setup-token` token in `~/.zshrc`), so unattended
judge calls do not time out. Launch runs from a shell that has read `~/.zshrc`.

Upgraded the same day (user rule: run the latest versions and record them):

| tool | was | now | verified by |
|---|---|---|---|
| Claude Code CLI | 2.1.346 | **2.1.357** (2026-12-23, npm) | exp-123 smoke (Opus/Sonnet 5.6 ids, effort, cost) |
| Claude Code CLI | 2.1.325 | **2.1.330** (2026-11-22) | 2.1.325 Fable 5.2 id + `--effort` smoke (exp-97); 2.1.322 ran exp-94/95 |
| codex-cli | 0.167.2 | **0.171.0** (2026-11-22, brew cask) | `gpt-6.2-sol` / `gpt-6.2-astra` smoke (exp-98); 0.167.x ran exp-92/93 |
| llama.cpp (brew) | 0.7.0 (b11669) | **0.9.0 (b12110)** | Nemotron Bolt probe: no longer crashes (see exp-90) |
| Hermes venv Python | 3.11.0 | **3.12.13** (2026-12-15, same packages) | Hermes' MCP launcher needs `tarfile` `filter=` (≥3.11.4): on 3.11.0 no MCP server could start. Found by the exp-109 smoke |
| hermes-lcm plugin | d2618c7 (2026-07-09) | **6d5b946** (upstream main 2026-12-07; rollback tag `retort-rollback-d2618c7`, db copy `lcm.db.pre-upgrade-d2618c7`) | exp-119 smoke (see exp-119) |
| Hermes agent | v0.23.0 | **v1.0.8** (2026-12-20; old venv kept as `.venv-v0230`) | exp-117 smoke (see exp-117) |
| Hermes agent | v0.22.2 | **v0.23.0** | exp-96 smoke (2026-11-12): first try crashed in 10 s, because `--provider llamacpp` now means Hermes' own managed server (#67). It also migrates its config to v52 (`model: {default, context_length}`, `agent.max_turns`) and then ignores root keys. Both fixed in retort (c4275b7b). Re-smoke: python pass in 140 s, real tool calls, server `/props` temp 0.6 / top_p 0.95 / top_k 20 / repeat 1.0 / n_ctx 262144, and Hermes' resolver returns 262144 with or without the pin. **Also:** its gateway needs `stop --yes` (#69), and its terminal uses a login-shell PATH (Node 22, python.org python3), not retort's. retort now pins it via `terminal.shell_init_files` (#71) |

---

## PLAN 2026-10-17 — run order for the next batch (autonomous; one experiment at a time)

Chosen for **information per dollar**. Every claude/codex run is isolated (`agent_context=mcp-cleared`);
CLI **2.1.302** at the time; 2.1.319 since 2026-11-06 (2.1.287 priced `claude-haiku-5-5` at `costBasis: unknown`, ~40× list — the Sonnet 5.5
trap again; 2.1.302 matches list to 5 decimals). Soft budget for the batch: **~$200**; anything
bigger goes back to the user first.

| # | experiment | why now | est. |
|---|---|---|---|
| 1 | **finish exp-81 + exp-82 brazil-73** (resume) | completes the isolated Codex re-runs; started work | ~$50 |
| 2 | **exp-84 Haiku 5.5 effort ladder** (exp-74/77 shape, 36 runs) | new model, Luna-6 price; vendor says effort doubles its Terminal-Bench — the dial is first-order | ~$5–15 |
| 3 | **exp-85 GPT-6 Luna at low, 13 languages** (replaces the 6.1 Sol ladder — Codex is low + Luna/Terra only) | cheapest-stack question vs Haiku 5.5 | ~$1 + allowance |
| 4 | **exp-71 DWQ on the hard task** (local, 20 runs) | $0, long — overnight slot | $0 |
| 5 | **Haiku 5.5 vs Luna 6 on the 13-language routine grid** | only if exp-84 shows Haiku clears routine — cheapest-stack question | ~$5 |
| 6 | exp-70 Fable 5.1 13×2 grid | premium-tier featuring; ~$65 isolated — ask before spending | ~$65 |

**Codex constraints found 2026-10-17 (block #1 and #3 for now):**
- The Codex runs bill the **ChatGPT subscription**, not an API key: the limit message is "You've hit
  your usage limit … try again at 11:48 PM" (≈5 h windows). One brazil run exhausted a fresh window,
  so exp-81's 35 brazil runs need many windows unless the plan is upgraded or credits are bought —
  the user's call. Resume opportunistically after each reset.
- **codex-cli 0.156.1 rejects `gpt-6.1-sol`**: "not supported when using Codex with a ChatGPT
  account" (+ "Model metadata … not found"). `npx @openai/codex@0.163.0` gets past that check and only
  hits the usage limit, so 0.163.0 probably supports it — **unproven until a run completes**. Upgrading
  the Homebrew cask changes the CLI for exp-81's pending resumes too, so finish or explicitly split
  those before upgrading. exp-85's smoke recorded a 2.9 s crash for this reason, not a model result.

**Hermes upgrade (user, 2026-10-17: "pull latest hermes and smoke test for changes"):** v0.20.5 →
**v0.22.2** (latest stable; `main` is daily canary tags). Queued after the Codex runs: checkout +
`uv pip install -e ".[all]"` into its venv, then a one-run routine smoke
(`experiment-71-dwq-hard-task/smoke-hermes/`, python, dwq4). Check before exp-71 proceeds: the agent's
file tools write inside the playpen (the 0.20 `$HOME` regression), provenance shows the EFFECTIVE
context 262144 / threshold 0.9 / sampling, the new version string, coverage, and a stall-free run.
Rollback: `git checkout 261a4efb90` + the same install. exp-71's agent label is now `hermes-0222`.
**Upgraded 2026-10-18 06:28 → `Hermes Agent v0.22.2 (2026.9.24) · stable`. The smoke CAUGHT A HERMES BUG:**
the run crashed in 32 s — every tool call failed with `No module named 'snowballstemmer'`. v0.22.2
declares `snowballstemmer==3.1.1; python_version >= '3.14'`, but `tools/tool_search.py` imports it
unconditionally, and this venv is Python 3.11, so the install skipped it. Fixed by installing that one
pure-Python package into the venv (`tool_search` now imports). Without the smoke, exp-71 would have
recorded 20 false zeros indistinguishable from a model that cannot do the task. Smoke re-run queued
after exp-86; exp-71 waits for it. The provenance otherwise checked out: ctx 262144 / lcm, sampling as
preset; oMLX's global `max_context_window: 32768` is the same as exp-68/69 and does not bind (49 of 61
earlier hermes runs peaked above it, max 147,628).

**Blocked:** Gemini 4 Argon — no Gemini CLI installed, no API key in env, no pricing entry. Local
candidates (Nemotron 3.5 Bolt, LFM2.5-24B, Holo4-35B, …) — each needs a download + oMLX load check; one
is picked after #4 frees the machine.




## 0. exp-90 — Nemotron 3.5 Bolt 74B-A9B on llama.cpp  — BLOCKED 2026-10-19 (llama.cpp Metal kernel gap)

**Update 2026-11-06, llama.cpp 0.9.0 (b12110):** the ne20=9 kernel crash is **gone**. The full prompt runs
and returns structured `tool_calls`. It is still too slow: **164 tok/s prefill and 9.2 tok/s generation**,
roughly a 90 s prefill for a 15K-token agent prompt plus minutes per reply. Unblocked but low priority;
the text below is the 0.7.0 state.

**Not runnable at a useful speed on this Mac yet.** llama.cpp 0.7.0 (build 11669) loads the 22 GB GGUF and
answers an 18-token warm-up, then **crashes on the first real prompt**: `ggml_metal_library_compile_pipeline:
kernel not found … kernel_mul_mm_id_map0_ne20_9` — the Metal MoE matmul kernel has no instantiation for
**9 active experts** (Bolt's top-K is 9, cut from 22 in its parent). Forcing the mat-vec path with
`--ubatch-size 8` avoids the crash but runs at **18.5 tok/s prefill and 8.6 tok/s generation** — a 15K-token
agent prompt would take ~13 min, slower than ThinkingCap. 0 runs recorded, so no data was polluted.
**Unblocks when** llama.cpp ships the ne20=9 kernel (re-check on each brew upgrade), or when oMLX's mlx-lm
supports the `nemotron_h_puzzle` arch the community MLX ports use. **Harness to-do also found:** the run's
`provenance.json` recorded Hermes `ctx=262144` because provenance is captured BEFORE the stack reload writes
the preset's context (98304) into Hermes's config — the effective value was right, the record was not.


## 0. RESOLVED — Opus 5.5 completes the 13×2 grid and is now FEATURED  — 2026-09-23

**46/46, coverage 1.00 in every cell.** Routine n=3 on the 11 remaining languages, hard n=1 on all
13. Opus 5.5 is promoted into `FEATURED_STACKS` and leads the board. Written up in
[past-experiments.md](past-experiments.md#exp-75--opus-55-across-all-thirteen-languages-both-tasks--complete-2026-09-23).

Like-for-like against Opus 5 on brazil at low effort: python **$1.40 · 210 s vs $8.14 · 1121 s**, go
**$1.99 · 331 s vs $7.03 · 971 s** — 3.5–5.8× cheaper and 2.9–5.3× faster at identical coverage.
Rust has stopped being the hard language ($0.43, 54 s routine). Swift's 340 s routine wall-clock is
Apple build time, not model effort — its token count is ordinary.

**Open, and it needs a decision rather than a run:**
1. **The generated board's `$` columns mix effort levels across stacks and are not comparable.**
   Opus 5's `Hard: $26.48` pools its whole exp-55 effort ladder including $85 `max` cells; Opus 5.5's
   `$1.92` pools only `low`. Quoting them against each other overstates the gap as 13.8× when the
   like-for-like figure is 3.5–5.8×. Either the column should be restricted to a stated effort or
   the table should carry the caveat in-line.
2. **The 35B's featured predicate contradicts its own comment, and the published figure moved
   0.86 (57) → 0.73 (90) because of it.** The block's opening says early local experiments (16–20)
   "ran at bad configs (temp=1.0, 64/128K, wrong playpen) and are excluded on purpose — including
   them would report 0.28, not the tuned 0.83". Its closing says exp-18/19/20/21 "are in now",
   treating their absence as under-counting. Both cannot hold. The rest of the file's own rule —
   a featured stack is ONE qualified config, and distinct configs are never merged (the 4bit vs
   4bit-DWQ entries exist precisely to preserve that) — favours **excluding** them, which restores
   0.86. **Not changed unilaterally: it moves a published headline number.**

## 0. RESOLVED — GPT-6 Luna clears TypeScript  — 2026-09-23

**15/15.** `gpt-6-luna` scores 1.00 on python, go and typescript — the cell `gpt-5.6-luna` fails
**0/3** — at **7–9× lower cost** ($0.0069–$0.0167 a run; the whole grid was ~$0.17). TypeScript 5/5
vs 0/3, **Fisher exact two-sided p = 0.0179**, significant because the design was sized for it
(n=3 vs n=3 could not report below 0.10 even on perfect separation). python and go held at 5/5 as
controls, so nothing in the harness got easier. Written up in
[past-experiments.md](past-experiments.md#exp-76--gpt-6-luna-the-10-price-cut-clears-the-cell-its-predecessor-failed--complete-2026-09-23).

**Carried forward:**
1. **Luna 6 is now a featurable candidate** — it needs the 13×2 grid, and at ~$0.01 a run that grid
   costs well under a dollar. This is the cheapest path to a new featured stack this project has.
   It would also be the first cloud stack to be featured on *price* rather than on being frontier.
2. **`gpt-6-sol` is still unmeasured.** Deliberately deprioritised: it is Terra-class, and Terra
   saturates everything here, so it would produce another 1.00 grid. Worth running only against a
   task harder than brazil.
3. **Harness bug: `_find_skill` resolves from the cwd, and recover does not run from the repo.**
   `retort recover` failed re-evaluation with "evaluate-run skill not found" while the skill existed,
   leaving one run with NULL `requirement_coverage` — which reads downstream as a FAIL and would have
   published python as 4/5 in a perfect grid. Fix: resolve from the package root unconditionally
   (the fallback already exists, but only after the cwd walk).

## 0. RESOLVED — Opus 5.5 on the effort ladder  — 2026-09-23

Complete: 36/36 runs, 0 failed, **coverage 1.00 in every one** — so it is an efficiency result, as
pre-registered. **Use `low` with Opus 5.5**: python low is 35 s / $0.38 at coverage 1.00, where
`high` buys nothing for 2.1× the price and `max` costs 27× the money and 58× the clock for the same
result. Against Opus 5, 5.5 is **1.9–3.3× faster and 1.6–2.4× cheaper at low/medium/default/high**
(python p = 0.018, the design's exact floor), with the advantage **vanishing at xhigh and reversing
at max**. Written up in
[past-experiments.md](past-experiments.md#exp-74--opus-55-across-the-effort-ladder--complete-2026-09-23).

**The hypothesis was wrong in the opposite direction.** It predicted 5.5 would narrow Opus 5's 15.6×
cost ladder; 5.5 *steepened* it to 26.9× — because the bottom fell, not because the top rose. The
penalty for leaving the dial high has roughly doubled.

**Carried forward:**
1. **The CLI 2.1.197 → 2.1.280 confound** makes the cross-model gap a *stack* claim, not a model one.
   Evidence against it being pure harness overhead: the python saving by level is −82 s, −75 s,
   −248 s, −41 s, **+509 s** — it changes sign, which a constant overhead cannot. De-confounding is a
   ~$106 / ~5 h re-run of Opus 5's ladder on 2.1.280; worth it only if the gap must be defensible
   rather than indicative.
2. **`max` is unpredictable, not just dear** — a 3.2× within-cell wall-clock range (python
   [1030, 1688, 3333] s) against low's [34, 34, 38]. Worth its own look if anyone relies on max.
3. **Opus 5.5 on the full 13×2 grid** would make it featurable, the same gap exp-70 fills for Fable
   5.1. Given the low-effort numbers here (~$0.38–0.44 a routine run), that grid is now *cheap* —
   materially cheaper than exp-70's ~$110 estimate for Fable 5.1.

## 0. RESOLVED — Astra on the hard task  — 2026-09-11

Complete at n=3 per language. Astra clears brazil at low effort in all 6 cells: python 1.00 · $2.01 ·
517 s, go 1.00 · $2.72 · 650 s — **~3.2× cheaper and ~1.8× faster than Opus 5, ~6.2× dearer than
Terra**, all at 1.00. Written up in
[past-experiments.md](past-experiments.md#exp-73--gpt-6-astra-on-the-hard-task-at-low-effort--complete-2026-09-11).

**The blocking finding for future cloud work: `brazil-soccer-mcp` no longer discriminates between
frontier models.** Astra, Opus 5 and Terra are all 1.00 at low effort; only price and clock differ.
Measuring further frontier models on brazil will keep returning 1.00.

**Next, in priority order:**
1. **Design a task harder than brazil.** This is now the binding constraint on all cloud-model
   experiments here. Without it, every new frontier model produces another saturated grid.
2. **Replicate the comparators at low effort on brazil** — Terra is cheap (~$0.39/cell, so n=3 is
   ~$1.20) and would turn exp-73's range argument into a tested one. Opus 5 is ~$7.60/cell and is
   only worth it if the Astra-vs-Opus-5 gap needs to be defensible rather than indicative.

## 0. RESOLVED — GPT-6 Astra at low effort  — 2026-09-09

Astra (`gpt-6-astra`) measured at low effort on rest-api-crud: 1.00 on all four languages, **$0.79/run
mean vs Fable 5.1's $1.30 (1.64× cheaper) but 1.69× slower**, and ~3.6× Terra's cost. A $50/M list
price does not make Opus-class bills — codex stays terse. Written up in
[past-experiments.md](past-experiments.md#exp-72--gpt-6-astra-at-low-effort-vs-the-frontier-set--costtime-result-2026-09-09).
Codex rate-limited at 11/12 (typescript n=2). **Follow-up: Astra on the HARD task** (`brazil-soccer-mcp`),
where routine saturation lifts and frontier reasoning could separate — gated on codex budget ($50/M
output makes a hard-task grid a large spend).

## 0. exp-70 — Fable 5.1 across the full grid, at LOW effort  — SUPERSEDED 2026-11-12 by Fable 5.2

**Superseded:** Fable 5.2 (released 2026-11-09) cleared the routine task 13/13 at low in exp-94/95
([write-up](past-experiments.md)). Running 5.1's grid now would measure a retired model. The remaining
gap was the **hard task on 5.2**, run as exp-97 on 2026-11-14: 13/13 at \$5.43 a cell, 1.3–2.7× Opus
5.5, so it does not change the board ([write-up](past-experiments.md)).

*Original plan, kept for the record:*


**The gap:** Fable 5.1 has been measured on one task and four languages (exp-65), so it cannot be
featured in `optimal-blog.md` — every featured stack carries the 13-language × 2-task grid. And
exp-65 settled its operating point: **low effort** is 1.68× faster and 1.45× cheaper than default at
identical coverage (p = 0.0015 / 0.0010, n=12 per arm). So the grid should run at low, not default.

**Design:** `claude-fable-5-1 × effort=low × language{13} × task{rest-api-crud, brazil-soccer-mcp}`,
n=3 screening (the incremental principle: only the new model runs; compare against master.db).
26 cells × 3 = 78 runs. Priced from exp-65's completed cells, ~$1.2 per routine run and ~$5 per hard
run → **~$110**. Pass-proportion is the response here (Fable 5 was 1.00 everywhere, so this asks
whether 5.1 holds that); time and cost come free.

**What it answers:** whether 5.1 belongs in the featured table, at what price, and — because 5.0 has
the same grid — the cost question §2 below asks, on 26 cells instead of one.

## 2. Fable 5.0 vs 5.1 — is the point release MORE expensive?  — OPEN, folded into exp-70


The effort question is answered and moved to
[`past-experiments.md`](past-experiments.md#exp-65--fable-51-does-the-point-release-move-time-and-cost--yes-for-effort-2026-09-01):
low effort is 1.68x faster and 1.45x cheaper than default at identical coverage (exact paired
permutation p = 0.0015 / 0.0010, n=12 per arm). **Use low effort with Fable 5.1.**

**What exp-65 could NOT settle.** On the one cell both models have run, 5.1 looks *more expensive*
than 5.0 — 1.74x the wall-clock and 2.19x the tokens at low effort. Three reasons that is a flag and
not a finding: n=3 vs n=3 (below the exp-63 threshold), 5.1's spread on that cell is wide
([59.9, 108.5, 87.5] s), and the Claude Code CLI moved 2.1.250 -> 2.1.257 between the two runs, so
**agent version is confounded with model version**. That confound cancels within exp-65 (both arms
share one CLI) but NOT across models.

**To settle it:** exp-70 gives 5.1 the same 26-cell grid 5.0 already has, on the current CLI. That
answers this on 26 cells at once; the standalone ~$12 re-run of 5.0 is only needed if exp-70's
numbers are ambiguous. Cheap, and it is the difference between "the new release costs more" as
gossip and as a measurement. Note this contradicts the earlier judgement that Claude versions are not
significant — that judgement was made about the effort experiment, where it was correct.


## 3a. Harness to-do from exp-71 (2026-10-18)

- **Provenance records the agent's context before the stack reload applies the preset (exp-90).** It said Hermes `ctx=262144` while the preset had set 98304 in Hermes's config. Capture the agent context after the reload, or re-read it per run, so provenance reports the effective value (CLAUDE.md's rule).

- **A crashed `--resume` re-run does not refresh `rep<N>-failed` (exp-89).** The archive keeps the earlier attempt and its scores, so a later attempt's work (1,654 lines on brazil) is lost from the record. Archive a re-run's playpen over the previous failed one (or alongside it as `-attempt2`).

- **Second-chance passes are counted inconsistently (exp-88).** `aggregate` documents a `second_try` pass as HALF credit toward pass-proportion, but `report optimal`'s `PASS_SQL` counts it as a full pass, so every board and routing cell that contains a second-try pass overstates reliability. Decide the rule once, apply it in `PASS_SQL`, and regenerate — it moves historical cells, so it needs its own commit and a blog note.

- **Persist the guard's kill reason per attempt.** `kill_reason` (stall / hard wall) is only in the in-memory `RunArtifacts`, and the self-repair second chance replaces it, so a first attempt's stall is not recorded anywhere — exp-71 had to infer stalls from durations. Write it to `_meta.json` and as a `_killed_by` run_result for each attempt, so stall rate is a queryable response.

## 3. Harness to-dos surfaced by exp-63–69

- **Stall rate as a first-class reported column.** The archive already records it (`status='crashed'`)
  and it separated builds far faster than pass-proportion did — 0.80 vs 0.00 was visible at n=10
  where pass rates needed the extremes to reach significance. `retort report optimal --health` and
  the per-language matrix should carry it. A screen for any new local build: 10–20 runs, read the
  stall rate, *then* decide whether a pass-proportion grid is worth running.
- **`graph_usage_score` overloads 1.0** for "not applicable" and "graph consulted" (exp-63). Return
  `None` for N/A so those rows leave any aggregate. Related: the `test_coverage == 0` gate zeroes it,
  so "ignored the graph" and "the run failed" are indistinguishable.
- ~~Smoke workspaces contaminate master.db~~ — **DONE 2026-09-04**: `aggregate` now skips any
  `smoke*` task sub-dir, and `retort aggregate --allow-shrink` exists so the resulting shrink is
  explicit. exp-64's and exp-62's smoke rows are gone (1227 → 1221).

## §3. Inference-lever sweep (issue #40)  — CLOSED 2026-09-04

| lever | status | where |
|---|---|---|
| Sampling | DONE | exp-27; exp-66 (does not rescue 4-bit) |
| Quant level | DONE | exp-64 (4 vs 8), exp-67 (6-bit: two curves) |
| Quant scheme | DONE | exp-68 (DWQ: error not bits), exp-69 (generalises), analysis note (80B corroborates) |
| **Speculative decoding / MTP** | **BLOCKED at two levels** | see below |
| MoE vs dense | open, low | needs a matched-size dense model; none on hand |
| K/V + context quant | deprioritised | memory lever; context is not our bottleneck |

**The headline from the tier:** the lever that mattered most is *quantization error*, and the failure
it causes in agentic use — circling in a tool loop until the guard kills it — is one that perplexity
and single-turn benchmarks structurally cannot observe. Per-model, not per-bit-width: the 80B's
4-bit build stalls at 0.04 where the 30B's stalls at 0.80. **Measure the stall rate.**

**Speculative decoding is blocked, verified 2026-09-04, at two levels — not "needs a draft model"
as previously recorded:** (1) oMLX 0.5.0rc1 exposes no speculative-decoding configuration at all
(no flag in `omlx-cli serve --help`, no key in `settings.json`); (2) no MTP-weighted MLX build exists
for either coder model (HF search: zero hits). A draft model cannot unblock a serving layer that
cannot consume one. Revisit when oMLX ships it. Nanbeige4.2-3B stays on the candidate list as a
*subject*, not as an unblock.

**Closed without running:** scheme-vs-scheme on the 80B (`mxfp4` vs `4bit`). At a 0.04 stall rate
there is no pathology to fix; one SQL query replaced ~42 GB and ~7 hours.

## M3. Make the test suite fast  — 226.6s → 80s (2026-08-22), 20s short of the bar

**Measured 2026-08-17: `pytest tests/unit` takes 226.6 s.** That is slow enough that it stops being
run between edits, which is how a suite stops protecting anything. **Now 80 s** — same tests, none
removed, suite green. The 60 s done-criteria is not met; what remains is described at the end.

### The 53 s test was spending money, not just time

M3 said to explain it before optimising it, and the explanation is worse than slow. The test patched
`retort.cli._invoke_claude_skill` and `_invoke_claude_skill_prompt`. `_run_auto_evaluation` calls
neither — it calls `_invoke_judge_prompt`. Both stubs did nothing, the real function ran, and it
shelled out to a live judge. Proved by recording every subprocess the test launches:

```
35.38s  claude -p Follow skill at /private/var/.../pytest-851/test_auto_...
```

A real Claude invocation, **billed to whoever ran `pytest tests/unit`**, on every run, for weeks. The
53 s → 58.8 s "growth" was judge latency, nothing more. Nothing ever failed, because a stub that
silently stops matching the code it stubs is invisible — it surfaces only as a number in
`--durations` that nobody reads.

Fixed by patching the function actually called, and **guarded**: an autouse fixture in
`tests/conftest.py` fails any test that launches `claude`/`codex`/`gemini`/`opencode`/`hermes`/`omp`,
naming the command; integration tests opt out with `@pytest.mark.allow_billed_cli`.
`tests/unit/test_billed_cli_guard.py` pins the guard itself.

### One venv per session instead of one per test

`ensure_python_env` builds a throwaway venv per call and pip-installs the project's inferred imports.
`test_scoring.py` was creating eleven, and `successful_artifacts` writes `from fastapi import
FastAPI` — so four tests asserting metric *names and ranges* were each paying a real `pip install
fastapi`. A session-scoped venv is now built once and reused via a `venv` symlink.

**Deliberately not applied to `TestPythonEnvPreparation`:** the reuse path skips dependency
inference, which is the thing those tests exercise — sharing there would have made them pass without
testing anything. And deliberately not applied in production: one shared venv across projects would
let a project that forgot to declare a dependency pass on a neighbour's install.

### What is left, and why 60 s is not free

| remaining | cost | notes |
|---|---:|---|
| `test_runner.py` | ~24 s | many small real-toolchain provisions |
| `TestPythonEnvPreparation` | ~15 s | irreducible — it tests venv building **by building venvs** |
| `test_quiet_pytest_project_is_not_false_failed` | 7.4 s | runs a real pytest suite; that is the point of it |
| `test_no_regression_actually_runs_python_suite` | 5.1 s | same |

Closing the last 20 s means either sharing fixtures inside `test_runner.py`, or M3's option 3 —
marking the genuine integration tests and excluding them by default. **Option 3 does not satisfy this
entry's own done-criteria** ("under 60 s *with the same number of behaviours covered*"), so it needs
a deliberate decision rather than a quiet default change.

**The original profile (2026-08-17), for the record:**

| test | time | share |
|---|---:|---:|
| `test_evaluation.py::test_auto_evaluation_swallows_skill_failure` | **53.3 s** | 23% |
| `test_scoring.py::TestScoreCollector::test_collect_all_metrics` | **21.3 s** | 9% |

**The 53 s one is a SMELL, not just a slow test.** It patches both `_invoke_claude_skill` and
`_invoke_claude_skill_prompt` and still takes 53 seconds — so the time is going somewhere that is
NOT the path it thinks it is stubbing. Find out where before optimising it: either the test is
exercising a real subprocess/timeout nobody intended, or `_run_auto_evaluation` has a slow branch
that no one has looked at. Both are worth knowing independently of speed. Do not simply add a mock
until the 53 seconds is explained.

**`test_scoring.py` dominates the rest** — 10 of the 12 slowest tests, 108 test functions, most
shelling out to a real toolchain (pytest, go, npm) inside a temp project. Options, cheapest first:
1. **Share fixtures.** Many build a near-identical throwaway project per test; a session-scoped
   fixture per language would cut most of the repetition. Check they do not mutate it.
2. **Collapse the repetitive ones.** `TestPythonEnvPreparation` and `TestTestQualityScorer` each
   have several tests differing only in a fixture detail — parametrize.
3. **Mark the genuinely-integration ones** `@pytest.mark.slow` and default to excluding them, with
   CI running the full set. Keep the fast/slow split honest: a test that shells out to `go build` is
   not a unit test, and pretending otherwise is why the suite got here.

**What NOT to delete.** The recent additions are deliberately behaviour-pinning and cheap —
`test_go_entrypoint`, `test_factual_accuracy`, `test_promotion_*`, `test_pass_definition` are all
sub-second and each pins a bug that shipped. Low-value means *asserts a fixture's shape* or
*duplicates another test*, not *recently added*. The exact-list registry assertions were already
removed for exactly that reason (they were change-detectors that broke twice in a week while the
code was correct).

**Done-criteria:** `pytest tests/unit` under 60 s with the same number of behaviours covered, and no
test that patches a path and then spends its time somewhere else.

---


## 5. exp-54 — does a Codex judge agree with the Opus judge?  — SCOPED DOWN (token budget)

`requirement_coverage` is an LLM's opinion, and PR #45 made the judge configurable — so it is a
variable nobody has measured. If two judges disagree about the same artifact, pass-proportions from
differently-judged experiments cannot be pooled and master.db's `judge` column becomes load-bearing.

**Scope reduced (user, 2026-07-28: limited Codex token budget).** Re-judge only the **6 passing
exp-53 runs** (python + go) with `codex:gpt-5.6-terra` and compare run-for-run against the opus-4.8
verdicts they already carry. The 3 TypeScript failures are excluded: they were never evaluated (the
mechanical gate stops before the judge), so there is no Opus verdict to compare against and judging
them would spend tokens for nothing.

Judge is the ONLY variable — same archived artifacts, same pinned checklist. Deliberately not fresh
runs, which would confound judge disagreement with run-to-run variance.

**Report:** per-run agreement, direction of bias, and the number that decides pooling — how many runs
would CHANGE pass/fail under the other judge.

**Readiness + a methodological caveat (2026-08-26).** Runnable: a `CodexJudgeRunner` exists and is
registered in `available_judges()`, selected via `evaluation.judge` (NOT `--eval-model`, which only
takes a model id). The six exp-53 inputs are present and all carry `claude-code:opus-4.8` verdicts;
the three typescript runs are correctly excluded — two failed and the third has no
`requirement_coverage`, so there is no Opus verdict to disagree with.

But **all six exp-53 runs sit at `requirement_coverage` exactly 1.00**, which makes this a one-sided
comparison: agreement is close to automatic, and the only disagreement the design can detect is
DOWNWARD. A judge-agreement study wants verdicts spanning the range, not a saturated baseline.

Better-spread candidate sets already exist in master.db, all opus-judged:

| experiment | n | at 1.0 | below | range |
|---|---:|---:|---:|---|
| exp-16 qwen3coder bookshop 256k | 12 | 6 | 6 | 0.67–1.00 |
| exp-38 alllang 80B fullctx | 15 | 10 | 5 | 0.25–1.00 |
| exp-41 repair 80B fullctx | 5 | 0 | 5 | 0.33–0.92 |

Not overriding the user's exp-53 scoping — that was a deliberate token-budget decision. Flagging
that the same budget spent on, say, exp-41's five below-ceiling runs would answer the pooling
question with far more power, since every one of them CAN move in either direction.

**Standing decision: opus-4.8 remains the scoring judge here.** This measures the alternative rather
than adopting it. Note also that exp-53's code was *written* by a Codex model, so a Codex judge
agreeing is a same-vendor loop and weaker evidence than it looks.

## 4. Methodology: harness-orchestration factor (`retort-metaharness`)  — SIDE-BRANCH, staged

> **SHARPENED DIRECTION (2026-07-24, user) — metaharness belongs in the `tooling` factor, and the
> integration is a closed loop with `optimal-blog.md`.** metaharness is an **optimization + memory
> layer that ROUTES to the best harness/model per problem**, minimizing cost at a high success rate.
> So it's a **`tooling` level alongside `beads`** (`tooling: {none, beads, metaharness}`) — NOT the
> orchestration-strategy DoE sketched below, and NOT the generic `LocalModelRunner` I built (that's a
> stand-in, now superseded by this). How it works:
> 1. **A full metaharness install is the `tooling: metaharness` capability.** When enabled, the run
>    hands the model/harness choice to metaharness's router (our harnesses = claude-code / hermes).
> 2. **Feed retort → metaharness (BUILT, retort side):** metaharness currently routes on hand-heuristics;
>    we drive it *mechanistically* from measured results. `retort report optimal --routing-json` emits
>    the per (task, language) **cheapest measured stack that clears its pass-bar** — e.g. python/go →
>    free local 35B (\$0 @ 0.85), rust/systems/niche → cheapest cloud model @ 1.00. That IS the routing
>    table (`optimal.routing_config` / `per_language_routing`). This is the "best starting point per
>    language/task" feed.
> 3. **The experiment:** `tooling{none, beads, metaharness} × language × task`, measuring **cost AND
>    success** — does metaharness (fed by optimal-blog) hit the cost/success optimum vs a fixed choice?
> 4. **Contribute back:** the retort-derived routing table goes upstream to metaharness, replacing its
>    heuristics — the closed loop (retort measures → optimal-blog → metaharness routes → contribute back).
>
> **Still to build:** the `tooling: metaharness` playpen capability (install + hand it the routing JSON +
> let it pick per cell), coordinated with ruvnet on metaharness's routing-config format. The retort feed
> (`--routing-json`) is done and tested.

> **What metaharness ACTUALLY is (per ruvnet's explainer, https://metaharness-explainer.vercel.app/ —
> corrects the framing below).** It is *"a factory for agent frameworks,"* not an orchestration-strategy
> set: `npx metaharness` **generates a branded, npm-publishable agent harness** that wraps a model. Its
> real features are **Router** (difficulty-routing to the cheapest model that clears your quality bar,
> ~1/10 cost), **Darwin Mode** (the wrapper self-tunes its settings, sandbox-tests, keeps only what
> measurably helps), **project-scoped Memory**, **Skills/agents**, and **`harness genome <repo>`** (a
> fit/build/safety/cost report card). It runs a **local MCP tool server + a repo-aware CLI** (default-deny
> governance, signed receipts) — **no external cloud solver**, and it is **model-agnostic**.
> **KEY: Hermes is one of its six native host platforms** (Claude Code, Codex, pi.dev, **Hermes**,
> OpenClaw, RVM) — so evaluating metaharness on OUR local models via Hermes+oMLX is a first-class,
> intended path, not a workaround.
>
> **Reconciliation the factor model needs:** the `harness_config` levels below mix *generic ReAct*
> concepts (base-ReAct, self-consistency-N, scaffold — retort's own, NOT metaharness features) with the
> real metaharness features (routed≈**Router**, +agenticow-memory≈**Memory**, +darwin-genome≈**Darwin
> Mode**). To evaluate the REAL tool, the cleaner factor is metaharness's own toggles — **Router / Darwin
> / Memory / Skills on-vs-off** — measured on a `npx metaharness`-generated **Hermes-targeted** harness.
> The "external solver" in `metaharness_runner.py` is really "a metaharness-generated harness for a
> host." Do this reconciliation WITH ruvnet.
>
> **Path B local backend — PLUMBING VERIFIED END-TO-END (2026-07-25).** Smoke-tested
> `LocalModelRunner._one_attempt` against a real local model (gpt-oss-20b via oMLX+Hermes, spec gate
> stubbed since it needs cloud tokens): **provision → Hermes execution → retort scorers all worked**,
> producing go.mod/main.go/main_test.go in 187 s. The cell itself scored 0.00 — verified GENUINE, not a
> harness artifact: the 20B emitted `main.go:12: missing import path`, so the code doesn't compile
> (`go build` reproduces it). Also confirmed `_hermes_session.jsonl` is written on a fresh run, so
> tool-consultation is verifiable for local metaharness cells too. **What remains before a real grid:**
> wire the spec gate (needs quota) and run the first factor sweep.
>
> **Path B — a LOCAL backend (no OpenRouter, no external solver) — IN PROGRESS (2026-07-22, user-directed).**
> Aligned with the above (Hermes is native). NOTE: the `LocalModelRunner` built here is a valid *generic
> local-orchestration* harness (base-ReAct / self-consistency / routed / scaffold as a stand-in) — a
> useful foundation, but it is NOT ruvnet's actual metaharness-generated harness. The real local eval:
> `npx metaharness` → Hermes-targeted harness → retort's DoE toggles Router/Darwin/Memory.
> Keep the existing OpenRouter path (`MetaHarnessRunner` → the external `METAHARNESS_SOLVER`) untouched
> (the contributor, ruvnet, will sort the solver out) and ADD a `backend: local` runner that drives our
> own Qwen 35B/80B via **Hermes + oMLX**. **Foundation confirmed:** oMLX returns OpenAI-format
> `tool_calls` for the 80B (`finish_reason: tool_calls`), so a local model can drive an agentic
> tool-loop exactly like a cloud one. **Done:** local model factor levels (`qwen-80b-local`,
> `qwen-35b-local`) + `factors.served_id`/`is_local_model` helpers. **To build (`retort_metaharness/local_runner.py`,
> a `CellRunner`):** compose retort's OWN pipeline in-process — `LocalRunner` (provision + Hermes
> execute on the served model) → `ScoreCollector.collect` (code_quality/test_coverage) →
> `cli._spec_conformance_passes` (requirement_coverage via the Opus spec-gate) → cost from
> `local_inference_cost` (~\$0). Map the generic factors: **base-ReAct** = one run; **self-consistency-N**
> = N runs, best by test_coverage; **routed** = 35B draft → escalate to 80B on gate-fail; **scaffold**
> {none, plan-and-solve, reflexion} = prompt injection. `+agenticow-memory`/`+darwin-genome` are the
> external solver's proprietary features → mark N/A on the local backend. **Why it matters:** unlike the
> frontier (exp-44/45 showed tooling is a no-op on strong models), the *weak local* models are exactly
> where orchestration (self-consistency, routing, reflexion) has real headroom — the prompt-lever
> finding predicts it should bite here. First run: `harness_config{base-ReAct, self-consistency-5,
> routed, reflexion} × model{qwen-35b, qwen-80b} × rest-api-crud`, n≥3, on the local stack.

There is an in-repo but **unused** methodology layer, [`retort_metaharness/`](../retort_metaharness/)
(console script `retort-metaharness`; 13 passing tests; not referenced anywhere else until now). It
makes the **agentic-orchestration harness itself** a first-class DoE factor — the axis Retort's main
grid can't currently decompose. Where the `agent` factor is coarse (claude-code vs hermes-local), this
crosses *orchestration strategy* with model/language/task and lets the ANOVA attribute variance to
**harness vs model vs language + interactions**:

| factor | levels |
|---|---|
| **harness_config** | base-ReAct · self-consistency-N · routed (cheap→frontier) · +agenticow-memory · +darwin-evolved-genome |
| **scaffold** | none · plan-and-solve · reflexion |
| **model** | deepseek-v4-pro · glm-5.2 · opus-4.8 · gpt-5.2 (via OpenRouter) |

It **composes** Retort's engine (design generator + aliasing, `analysis.anova`, `analysis.pareto`,
`classify_phase`) rather than forking it. The per-cell adapter is `src/retort/playpen/metaharness_runner.py`.

**Why it's worth doing:** it's the natural generalization of Retort's own headline finding — *"prompt is
a lever only in proportion to model weakness"* — from prompt → full orchestration, and it puts the
`routed` cost-vs-reliability tradeoff directly on the Pareto front.

**Honest prerequisites / risks (why it's a side-branch, not a promotion):**
- **The real harness lives outside the repo.** `metaharness_runner.py` is only an adapter; the
  routing/memory/darwin-genome logic is the external `METAHARNESS_SOLVER`. **No solver → only the $0
  `LocalStubRunner` fixture runs, which is explicitly *not* a benchmark.** Blocker #1.
- **Cloud-only + metered** (OpenRouter, key in `/tmp/.orkey`) — a different serving path from the
  local-model spine, and `self-consistency-N × frontier × replicates` gets expensive: needs a hard $ cap.
- **Results island:** it emits `results.csv` and analyzes *that* — it does **not** yet feed `master.db` /
  `retort aggregate` / `report optimal`. Merging is real work, deferred to Stage 3.

**Staged plan (agreed — cheapest→most valuable, each stage gates the next):**
1. **Stage 0 — de-orphan (this entry + a README pointer).** Done: the capability is now discoverable
   with its prerequisites stated up front.
2. **Stage 1 — $0 pipeline bookend.** Run `retort-metaharness smoke` (LocalStubRunner) as the
   "plumbing is green" pre-flight — already passing, zero OpenRouter cost. Satisfies the CLAUDE.md
   "verify before you spend" rule for this sub-system.
3. **Stage 2 — first real screen** *(gated on: solver available + OR key + a hard $ cap).* Deliberately
   small: `model{deepseek-v4-pro, opus-4.8} × harness{base-ReAct, self-consistency-5, routed,
   +agenticow-memory} × scaffold{none, reflexion} × language{python, go}` on `rest-api-crud`,
   fractional (0.5), aliasing reported, n=3. **Hypothesis up front:** harness_config's main-effect
   variance share is non-trivial vs model — else orchestration is a no-op on these tasks (a publishable
   null, like the prompt study).
4. **Stage 3 — confirm + Pareto** *(only if Stage 2 shows a real harness effect).* Full-factorial
   confirmation on the winning config + a routed-vs-frontier cost-Pareto, and **merge its responses
   into `master.db`** so a "harness maturity" row lands in the optimal-blog.

**Promotion rule:** keep it a documented side-branch (cloud-orchestration experiments only, never
touching the local-model spine) **until a Stage-2 screen shows harness-config variance is real** — then
invest in the solver dependency, master.db merge, and first-class docs.

## Candidate models to test next

<!-- SCAN-HEARTBEAT: the daily scan rewrites the next line on EVERY run, including
     days it finds nothing. Do not hand-edit it. If the date is more than ~2 days
     stale, the scan is not running — see "when the heartbeat goes stale" below. -->
**Daily scan last completed: 2027-01-02** (scanning for new coding models: 64GB-fittable open weights, and frontier cloud models/versions)

- 2026-09-08 — **GPT-6 Astra (OpenAI) — `gpt-6-astra`** — *the "new codex model"; added by hand
  because the daily scan's scope was open-weights-only until today (widened the same day, see the
  scan prompt). Facts from OpenAI's own model page, not a news story:* **$10 in / $50 out per 1M**
  (cached input $1, cache writes $12.50 = 1.25× input, so `retort.pricing`'s GPT-5.6 cache-write
  rule carries over — **added to `src/retort/pricing.py` 2026-09-08**), **1,050,000-token context**,
  128K max output, reasoning effort **low / medium / high / xhigh / max — no `ultra`**, unlike
  Terra/Luna/Sol. Rolled out to ChatGPT/Codex users 2026-09-03/04; in the API, AWS Bedrock and Azure.
  **Framing:** at 4× Terra's price this is OpenAI's frontier tier, so the comparison that matters is
  **Astra vs Fable 5.1 and Opus 5 on the HARD task** — the routine task is saturated at 1.00 for every
  frontier model and would measure nothing but cost. **Before any grid, one smoke cell:**
  `codex exec --model gpt-6-astra` on a single routine cell to (a) prove the id resolves through the
  local codex CLI — the binary contains "astra" but the id cannot be verified offline — and (b) read
  a real per-run cost, because at $50/M output a hard-task run could plausibly cost $10–30 and the
  codex token budget is limited. Size the design from that number, not from a guess.
  Sources: [OpenAI model page](https://developers.openai.com/api/docs/models/gpt-6-astra),
  [The New Stack](https://thenewstack.io/openai-gpt6-astra-benchmarks/).
- 2026-09-08 — **GPT-5.3-Codex-Spark (OpenAI) — `gpt-5.3-codex-spark`** — *relevant to §3's
  speed lever, not a frontier-quality candidate:* OpenAI's first model on Cerebras hardware, ~15×
  faster than earlier Codex models, text-only, **128k context**. **BLOCKED:** research preview,
  ChatGPT Pro only; API access limited to design partners; pricing not finalised — so it cannot be
  driven through `codex exec` today. Revisit when it reaches general API availability; if it does,
  it is the cheapest possible test of whether raw tok/s converts wall-clock stalls into passes.
  Source: [OpenAI announcement](https://openai.com/index/introducing-gpt-5-3-codex-spark/).
- 2026-09-23 — **GPT-6 Sol (OpenAI) — `gpt-6-sol`** — *released **2026-09-22**, 19 days after Astra,
  and the first frontier-tier candidate here that is CHEAPER than a model we have already measured.*
  Facts from OpenAI's own model page, not a news story: **$2 in / $10 out per 1M** (cached input $0.20,
  cache writes $2.50 = 1.25× input, so `retort.pricing`'s existing `gpt-6` cache-write rule carries
  over unchanged), **1,050,000-token context**, 922K max input, 128K max output, knowledge cutoff
  2026-04-20, reasoning effort **none / low / medium (default) / high / xhigh / max** — the same ladder
  as Astra plus `none`. Pitched at "complex coding and agentic workflows". **Reachable from the local
  CLI: `codex exec -m gpt-6-sol`, added to the picker in Codex CLI 0.156.x** — check `codex --version`
  before designing, the id is rejected on older builds.
  **⚠ `gpt-6-sol` is NOT in `src/retort/pricing.py`** (the table has `gpt-6-astra` and the three
  GPT-5.6 tiers only) — a run today reports **$0** and corrupts the cost columns. Add it before any
  cell: `TokenPrice(2.00, 0.20, 10.00)`.
  **Framing:** this is the interesting one of the pair. It is **one fifth of Astra's price** ($2/$10 vs
  $10/$50) at the same context and the same effort ladder, and it lands at exactly Sonnet 5's list
  price and half of Opus 5.5's. exp-72/73 established that routine work is saturated at 1.00 for every
  frontier model, so the routine grid would measure **cost and clock only** — which is precisely the
  axis a 5× price cut moves. The discriminating question is **Sol on the HARD task**, except that
  exp-73's blocking finding still stands: `brazil-soccer-mcp` no longer separates frontier models
  (Astra, Opus 5 and Terra are all 1.00 at low effort). **So Sol is a strong argument for the harder
  task the exp-73 write-up already lists as priority 1, and a weak one for another saturated grid.**
  As with Astra, one smoke cell first to prove the id resolves through the installed codex CLI and to
  read a real per-run cost before sizing anything.
  Sources: [OpenAI model page](https://developers.openai.com/api/docs/models/gpt-6-sol),
  [The New Stack](https://thenewstack.io/openai-gpt-6-sol-luna-release/),
  [VentureBeat](https://venturebeat.com/technology/openai-releases-gpt-6-sol-and-luna-models-slashing-api-costs-50-or-more).
- 2026-09-23 — **GPT-6 Luna (OpenAI) — `gpt-6-luna`** — *the cheap tier of the same 2026-09-22 drop,
  and the direct successor to the `gpt-5.6-luna` already in `master.db`.* **$0.10 in / $0.50 out per
  1M** (cached input $0.01, cache writes $0.125) — **a 10× cut on input and 12× on output against
  GPT-5.6 Luna's $1.00/$6.00**, and OpenAI states these are permanent, not introductory, prices.
  **1,050,000-token context** (vs 5.6 Luna's far smaller window), 128K max output, knowledge cutoff
  2026-05-18, same **none / low / medium / high / xhigh / max** ladder. `codex exec -m gpt-6-luna`.
  **⚠ Also NOT in `src/retort/pricing.py`** — add `TokenPrice(0.10, 0.01, 0.50)` before any cell.
  **Why it earns a slot on a list where the routine task is saturated:** GPT-5.6 Luna is the one
  frontier stack in the featured table that **does not** saturate — 0.67 routine / 0.33 hard in
  `optimal-blog.md`, the cheapest row at $0.09/$0.17 — so it is the only cloud comparator where
  **pass-proportion is still a live response**, not just cost. A successor at a tenth the price with
  four times the ladder and a 1M window asks a real question: does the cheap tier now pass? That makes
  it, unusually, a *better* screening candidate than Sol despite being the lesser model — the routine
  13-language grid would actually discriminate, and at $0.10/$0.50 a full grid is pocket change.
  Run it before Sol.
  Sources: [OpenAI model page](https://developers.openai.com/api/docs/models/gpt-6-luna),
  [The New Stack](https://thenewstack.io/openai-gpt-6-sol-luna-release/).
- 2026-09-23 — **Opus 5.5 silently reroutes to OLDER models — NOT a new candidate; a measurement-
  validity finding about the model exp-74/exp-75 are measuring right now.** Opus 5.5 (2026-09-22,
  $4/$20 per 1M, 20% under Opus 5) inherits Fable 5.1's safety classifiers for **cybersecurity,
  biology and distillation**; when one fires the request is **served by a different model** —
  cybersecurity mostly falls back to **Opus 4.8**, biology/distillation to **Opus 5**. In a multi-turn
  agent loop that means individual turns of a "`claude-opus-5-5`" cell can be answered by two
  generations of older model, which is exactly the kind of set-but-unverified stack parameter
  CLAUDE.md exists for — and it would be invisible in the archive, since the run's config still says
  5.5. **The good news is that it IS detectable and should be recorded per the tuning-parameter rule:**
  the fallback is reported in the response's **top-level `model` field**, in a
  `{"type": "fallback", "from": …, "to": …}` content block at each handoff, and in per-attempt
  **`usage.iterations`** entries. Retort's tasks are benign CRUD and MCP work, so the classifiers
  should not fire — but "should not" is the phrasing that has cost this project results before, and
  there are open `claude-code` issues reporting the same Fable 5 → Opus 4.8 fallback on **benign**
  deploy work. Worth a cheap check on an existing exp-74 archive before 5.5 numbers are published as a
  model claim rather than a stack claim.
  Sources: [The New Stack](https://thenewstack.io/claude-opus-5-5-release/) ·
  [benign-trigger issue](https://github.com/anthropics/claude-code/issues/67246)
- 2026-09-29 — **Claude Sonnet 5.5 (Anthropic) — `claude-sonnet-5-5`** — *released **2026-09-28**, the
  successor to the Sonnet 5 already in `master.db` (exp-15).* Facts from Anthropic's own model page,
  not a news story: **$2 in / $10 out per 1M**, cache read $0.20, cache writes $2.50 (5m) / $4 (1h) —
  **exactly Sonnet 5's list price, half of Opus 5.5 ($4/$20), and identical to GPT-6 Sol**.
  **1M-token context**, 128K max output, knowledge cutoff Jun 2026. **Adaptive thinking, default effort
  `high`** (Opus 5.5 defaults to `medium`), plus a new lowest thinking setting **`between_tools`** that
  turns off up-front thinking (valid at `high` or below). Reachable as `claude --model claude-sonnet-5-5`
  (also Bedrock `anthropic.claude-sonnet-5-5`). **Pricing:** the claude CLI reports its own
  `total_cost_usd`, so `src/retort/pricing.py` (OpenAI-only) does not need an entry — but check the
  installed CLI version knows the id before a cell. **Three recording traps per CLAUDE.md:** (1) default
  effort is `high`, not `low` — exp-65/74 showed the effort dial is the dominant cost lever on Claude,
  so set it explicitly and record it; (2) text between tool calls now comes back in `thinking` blocks
  and **forced tool use returns an error** — confirm the claude-code transcript parser still counts
  turns/tokens correctly on a smoke cell; (3) non-default `temperature`/`top_p`/`top_k` return 400.
  **Framing:** "near-Opus performance at half the price" (vendor claim). Routine and brazil are
  saturated at 1.00 for frontier models, so a grid measures **cost and clock** — the axis this release
  moves — and the natural comparison is **Sonnet 5.5 vs Opus 5.5 at `low`** and **vs GPT-6 Sol**
  (same list price, different vendor). Like Luna 6, a 13×2 grid at low effort should be cheap enough
  to make it featurable. The discriminating question still needs the harder-than-brazil task (exp-73).
  Sources: [Anthropic model page](https://platform.claude.com/docs/en/models/sonnet-5-5/overview),
  [The New Stack](https://thenewstack.io/claude-sonnet-55-launch/).
- 2026-09-30 — **GPT-6.1 Sol (OpenAI) — `gpt-6.1-sol`** — *released **2026-09-29** at DevDay, one week
  after the still-unmeasured `gpt-6-sol`; a point release that supersedes it as the Sol to measure.*
  Facts from OpenAI's own model page, not a news story: **$2 in / $10 out per 1M** — unchanged from
  GPT-6 Sol — but **cached input is $0.10, half of GPT-6 Sol's $0.20**; cache writes $2.50 = 1.25×
  input, so `retort.pricing`'s `gpt-6` cache-write rule carries over (`"gpt-6.1-sol"` does start with
  the `gpt-6` prefix). **1,050,000-token context**, 922K max input, 128K max output, knowledge cutoff
  2026-04-30. Reasoning effort **low / medium (default) / high / xhigh / max — `none` is NOT
  supported**, unlike GPT-6 Sol/Luna, so an effort ladder copied from a Sol 6 or Luna 6 workspace has
  one invalid level. Same-day in Codex for Plus/Pro/Business/Enterprise/Edu: `codex exec -m
  gpt-6.1-sol`. **CLI version is unverified** — a third-party guide shows it on codex-cli 0.155.0,
  while the GPT-6 Sol entry above records 0.156.x for that id; check `codex --version` and prove the id
  resolves on a smoke cell.
  **⚠ `gpt-6.1-sol` is NOT in `src/retort/pricing.py`** (checked 2026-09-30: the table has
  `gpt-6-astra`, `gpt-6-sol`, `gpt-6-luna`; `normalize_model` does not fall back to `gpt-6-sol`, so it
  returns `None`) — a run today reports **$0** and corrupts the cost columns. Add
  `TokenPrice(2.00, 0.10, 10.00)` before any cell; do NOT reuse the `gpt-6-sol` row, whose cached rate
  is 2× too high, and cache reads dominate agentic runs. **Second pricing trap:** requests with
  **>272K input tokens bill at 2× input/cache and 1.5× output**, and `pricing.py` has no long-context
  tier — check a brazil transcript's per-request prompt size before trusting a hard-task cost.
  **Framing:** vendor claims near-Astra agentic coding at a fifth of Astra's price — DeepSWE v1.1
  matching Astra and +6.4 over GPT-6 Sol, OSWorld 2.0 71.4 vs Astra's 73.5. Same list price as
  Sonnet 5.5 (exp-77, running) and GPT-6 Sol, so the natural cell is **6.1 Sol vs Sonnet 5.5 at
  matched effort**; with cache reads halved, its cost per run should undercut both if token counts
  hold. exp-73's caveat stands: routine and brazil are saturated, so this measures cost and clock.
  It should run **isolated** (exp-82's per-run `CODEX_HOME`), not under the inherited host config.
  *(A **GPT-6.1 Sol Ultrafast** tier — "up to 8× faster token generation" in Codex — is announced for
  "the coming days" with no id or price yet; re-check, it is the §3 speed lever on a cloud stack.)*
  Sources: [OpenAI model page](https://developers.openai.com/api/docs/models/gpt-6.1-sol),
  [The New Stack](https://thenewstack.io/openai-gpt-6-1-sol/),
  [Unite.AI](https://www.unite.ai/openai-unveils-gpt-6-1-sol-at-devday-with-new-codex-and-chatgpt-tools/),
  [release guide](https://www.developersdigest.tech/blog/gpt-6-1-sol-release-guide-2026).
- 2026-10-01 — **Gemini 4 Argon (Google DeepMind) — API id NOT YET PUBLISHED — BLOCKED, re-check.**
  *Announced **2026-09-30**; the first new Google frontier model this list has recorded as a candidate.*
  Facts from Google's own launch post: **introductory $2 in / $10 out per 1M** (cached input 95% off,
  i.e. ~$0.10), rising to **$4 / $20 after the introductory period** — so a cost column computed at
  one rate goes wrong when the other applies; record which. **Up to 1M output tokens** in a single
  response (vs 64K on earlier Gemini); input window not stated. Coding: **DeepSWE v1.1 77.9%**,
  AutomationBench #1 at 51.3%, CWE-bench 68% (vendor-reported). Thinking/effort levels not documented.
  **Not runnable today:** it is rolling out only to vetted Google Cloud customers, government and
  cyber partners via the **Fairwind Program**; paid-API and AI Ultra access is promised with no date,
  and **no stable public API model id** exists in the launch material. Also unverified: whether it is
  reachable through a coding-agent CLI retort drives (Gemini CLI or other) — check the installed
  runners before designing anything, and note `src/retort/pricing.py` would need an entry (with the
  intro/standard split) if retort computes its cost. **Framing:** same intro list price as Sonnet 5.5
  and GPT-6.1 Sol, and DeepSWE 77.9 is in the range GPT-6.1 Sol's vendor claims put it near Astra — so
  once an id ships, the natural cell is the same cost/clock comparison at matched effort; routine and
  brazil are saturated, so it too argues for the harder-than-brazil task (exp-73).
  Sources: [Google](https://blog.google/innovation-and-ai/models-and-research/gemini-models/gemini-4-argon/),
  [The New Stack](https://thenewstack.io/google-gemini-4-argon/),
  [MarkTechPost](https://www.marktechpost.com/2026/09/30/google-deepmind-unveils-gemini-4-argon-with-1m-output-tokens-for-coding-knowledge-work-and-cyber-defense/).
  *(GPT-6.1 Sol **Ultrafast** — re-checked 2026-10-01: still "coming soon", no id or price.)*
- 2026-10-08 — **Claude Haiku 5.5 (Anthropic) — `claude-haiku-5-5`** — *released **2026-10-07**; the
  first Haiku since 4.5 and Anthropic's direct answer to GPT-6 Luna.* Facts from Anthropic's own model
  page, not a news story: **tiered by prompt length — $0.10 in / $0.50 out per 1M for prompts ≤100K
  tokens, $0.50 / $2.50 above 100K**; cache read $0.01 (≤100K) / $0.05; cache writes $0.125 (5m) /
  $0.20 (1h) ≤100K, 5× that above. **1M-token context**, 128K max output, knowledge cutoff Jun 2026.
  **Adaptive thinking, default effort `medium`**; non-default `temperature`/`top_p`/`top_k` return 400.
  New tokenizer: the same text is **~30% more tokens than on Haiku 4.5**. Reachable as
  `claude --model claude-haiku-5-5` (also Bedrock `anthropic.claude-haiku-5-5`); check the installed
  CLI knows the id on a smoke cell. **Pricing:** the claude CLI reports its own `total_cost_usd`, so
  `src/retort/pricing.py` (OpenAI-only) needs no entry — but **the 100K tier is a real trap for agentic
  runs**: a long brazil session's later turns will cross 100K and bill at 5×, so a cost column read
  as "$0.10/$0.50" will be wrong; trust the CLI's figure, not a list-price projection. **Effort is a
  first-order lever here, not a detail:** vendor-reported Terminal-Bench 4.0 is **~39% at max effort
  vs ~20% at the default `medium`** (Sonnet 5.5 70.6, GPT-6 Luna 16.4, Haiku 4.5 0.0) — set, record
  and sweep it. **Framing:** same base list price as **GPT-6 Luna**, which exp-76 showed clears
  python/go/typescript at ~$0.01 a run — so the natural cell is **Haiku 5.5 vs Luna 6 at matched
  effort on the routine grid**, where pass-proportion (not just cost) is still a live response for a
  small model. Anthropic itself recommends Sonnet/Opus for demanding coding, so expect the hard task to
  discriminate. Cheap enough that a 13×2 grid at low/medium is pocket change.
  Sources: [Anthropic model page](https://platform.claude.com/docs/en/models/haiku-5-5/overview),
  [The New Stack](https://thenewstack.io/anthropic-claude-haiku-5-5/),
  [VentureBeat](https://venturebeat.com/technology/anthropic-launches-claude-haiku-5-5-with-90-api-price-reduction-matching-gpt-6-luna).
- 2026-10-14 — **Gemini 4 Argon is now GENERALLY AVAILABLE — `gemini-4-argon` — UNBLOCKS the 2026-10-01
  entry above** (same model, not a second candidate). Google opened it to the paid Gemini API, AI Studio
  and Antigravity on **2026-10-13**. Facts from Google's own docs, not a news story: the models page
  lists **`gemini-4-argon` as Stable**, with a **unified 1M context and decodes up to 1M tokens**. Pricing
  page, standard tier per 1M: **$2 in / $10 out (thinking billed as output), cached input $0.10 —
  introductory through 2026-11-30; $4 / $20 / $0.20 from 2026-12-01**. Batch/Flex are half that,
  Priority 1.8×. No long-context tier listed; **implicit caching only** (no explicit cache writes); no
  free tier. Thinking/effort levels are still **not documented** — find them on a smoke cell and record
  them per CLAUDE.md. **Reachability is the open gate:** retort drives the `claude` and `codex` CLIs, and
  nothing confirms the Gemini CLI (or another runner retort has) accepts this id yet; its docs still
  show only Gemini 3. Check the installed runners before designing anything. **`src/retort/pricing.py`
  has no Gemini entry**, so if retort computes this cost a run reports **$0** and corrupts the cost
  columns. Any entry also needs the **intro/standard date split**: a cell run before 12-01 and one after
  are not cost-comparable at a single rate, so record which rate applied. **Framing unchanged from the
  10-01 entry:** same intro price as Sonnet 5.5 and GPT-6.1 Sol. Routine and brazil are saturated for
  frontier models, so a grid measures cost and clock. The discriminating question still needs the
  harder-than-brazil task (exp-73). Running before 11-30 gets the intro rate.
  Sources: [Gemini models page](https://ai.google.dev/gemini-api/docs/models),
  [Gemini pricing](https://ai.google.dev/gemini-api/docs/pricing),
  [The New Stack](https://thenewstack.io/category/ai/) (2026-10-13),
  [VentureBeat](https://venturebeat.com/technology/google-makes-gemini-4-argon-broadly-available-with-limited-time-low-api-pricing-of-2-10-per-1m-token).
- 2026-10-15 — **GPT-6.1 Sol Ultrafast is now in the API — a speed TIER of the already-listed `gpt-6.1-sol`,
  not a new model; updates the 2026-10-03 exclusion note.** Announced **2026-10-08**: "near-Astra
  intelligence at up to 8× faster than Sol Standard", **$12 in / $60 out per 1M** (1.2× Astra, 6× Sol
  Standard), API in all regions; in Codex/ChatGPT Work only for Pro 500, usage-based Enterprise and
  credit-based Edu. **Invocation is unverified** — no model id or `service_tier` value appears in the
  release notes (Codex 0.162.0 mentions Ultrafast tiers only for Bedrock Astra), so find it in OpenAI's
  model docs before designing. **`src/retort/pricing.py` has no tier-aware rate**: an Ultrafast run on
  the `gpt-6.1-sol` id would be costed at Standard's $2/$10, understating cost 6×. Also context: Codex
  0.161.0 (2026-10-08) made `gpt-6.1-sol` the CLI **default** — an unpinned codex cell now silently runs
  6.1 Sol, so always pass `-m` explicitly. **Why it matters:** the §3 speed lever on a cloud stack —
  same weights class, only throughput varies — so a matched Sol Standard vs Ultrafast cell measures
  whether tok/s alone moves wall-clock and pass-proportion. Sources:
  [Releasebot (OpenAI)](https://releasebot.io/updates/openai),
  [LLM Gateway timeline](https://llmgateway.io/timeline).
- 2026-10-18 — **Muse Wonder (Meta) — `muse-wonder-1.0` — BLOCKED on reachability, re-check.** *Released
  **2026-10-12**; Meta's first frontier-tier API model and the first Meta entry in Track B.* Facts from
  secondary trackers (Meta's own developer docs could not be fetched; the API labels it **preview**):
  **$4 in / $20 out per 1M** — exactly Opus 5.5's list price — cached input reported at $0.20, **1,048,576-token
  context**, text/image/video/audio in, text out. Reasoning effort sources disagree: Cursor's docs list
  **minimal / low / medium / high (default) / xhigh / max** (`none` reportedly returns 400); the Muse Code
  CLI's `/effort` lists `ultra` too — find the real ladder on a smoke cell and record it. **Muse Wonder Full**
  (the stronger sibling, AA index 56 vs Wonder's 52; Opus 5.5 is 58 per Meta's own table) is **not on the API**
  — only inside Meta's **Muse Code** terminal agent on its Power/Maximum Usage plans. **Not runnable today:**
  it is not reachable via `claude --model` or `codex exec --model`; retort would need a Muse Code runner (or
  a Cursor/other CLI it already drives), and `src/retort/pricing.py` has **no Meta entry**, so a run costed by
  retort would report **$0**. **Framing:** same list price as Opus 5.5, so the natural cell is cost/clock vs
  Opus 5.5 at matched effort; routine and brazil are saturated for frontier models, so it again argues for the
  harder-than-brazil task (exp-73). A Muse Code runner would also be the only way to reach Wonder Full.
  Sources: [Meta model card](https://dev.meta.ai/models/muse-wonder/),
  [MarkTechPost](https://www.marktechpost.com/2026/10/13/meta-muse-wonder-muse-wonder-full-release/),
  [Cursor docs](https://cursor.com/docs/models/muse-wonder),
  [LLM Reference](https://www.llmreference.com/provider/meta-model-api/muse-wonder).
- 2026-11-06 — **GPT-6.1 Terra (OpenAI) — `gpt-6.1-terra`** — *released **2026-10-26**; the successor to
  the `gpt-5.6-terra` already in `master.db` and the cheapest Terra yet.* Facts from OpenAI's own model
  page, not a news story: **$1 in / $5 out per 1M**, cached input **$0.05**, cache writes $1.25 (30-min
  retention) / $2.50 (12-hour) — i.e. 1.25× input, so `retort.pricing`'s `gpt-6` cache-write rule carries
  over (`"gpt-6.1-terra"` starts with `gpt-6`). **1,050,000-token context**, 922K max input, 128K max
  output, knowledge cutoff 2026-06-01. Reasoning effort **none / low / medium (default) / high / xhigh /
  max** (unlike 6.1 Sol, `none` IS supported). Long-context tier: prompts >272K input bill 2× input/cache
  and 1.5× output, which `pricing.py` does not model. Reachable as `codex exec -m gpt-6.1-terra` on
  **codex-cli ≥ 0.159.0** (per third-party guides citing the Codex models page; Plus/Pro/Business/
  Enterprise/Edu) — prove it resolves on a smoke cell, given the 0.156.1 `gpt-6.1-sol` rejection recorded
  in the 2026-10-17 plan. **⚠ `gpt-6.1-terra` is NOT in `src/retort/pricing.py`** (checked 2026-11-06;
  `normalize_model` does not fall back to `gpt-5.6-terra`, so it returns `None`) — a run today reports
  **$0** and corrupts the cost columns. Add `TokenPrice(1.00, 0.05, 5.00)` before any cell. **Framing:**
  half 6.1 Sol's price, 10× Luna 6's. Terra 5.6 saturates routine and brazil, so a grid measures **cost
  and clock** — the natural cell is 6.1 Terra vs 6.1 Sol and vs Sonnet 5.5 / Haiku 5.5 at matched low
  effort; OpenAI pitches it at form-filling / computer-use agents rather than coding, so check coding
  holds. Sources: [OpenAI model page](https://developers.openai.com/api/docs/models/gpt-6.1-terra),
  [YourStory](https://yourstory.com/ai-story/gpt-6-1-terra-lower-api-pricing-developers),
  [Codex access guide](https://horadecodar.com.br/gpt-6-1-terra-onde-acessar/).

New open-weight coding models found by the daily scan that plausibly fit 64GB at 4-bit; promote to a
numbered experiment when prioritised.

**When the heartbeat goes stale.** A silent scheduler failure is the reason this line exists. The
scan stopped dispatching on 2026-07-28 and nobody noticed for six days, because a scan that finds
nothing used to leave *no trace at all* — an outage and a quiet week looked identical in this file.
The task also still listed as `enabled: true` with a healthy-looking `nextRunAt` throughout, so the
task list did not reveal it either. The cause was `per_task_limit (active=1, limit=1)`: a run from
2026-07-28 never terminated, so every later firing was skipped with
`[CCDScheduledTasks] Skipping dispatch … per_task_limit`. To diagnose a stale heartbeat: check
`~/Library/Logs/Claude/main*.log` for that line, then toggle the task off/on; if the counter
survives the toggle, restart the Claude desktop app, which clears the in-memory state.

- *(**Laguna XS 2.1** was gate-probed 2026-07-21 and is BLOCKED: its `laguna` arch isn't in
  mainline oMLX/llama.cpp yet (support PRs unmerged) — see past-experiments.)*
- 2026-07-22 — **Qwen3.6-27B (dense, MTP)** — Apache 2.0 dense 27B, flagship-level agentic
  coding (reported to beat the Qwen3.5-397B-A17B MoE on coding benchmarks); ~16.8 GB at
  Q4_K_M so it fits 64GB with huge headroom. Tool-calling / agentic-coding native. GGUF ships
  (e.g. `unsloth/Qwen3.6-27B-MTP-GGUF`) and **MTP is merged in mainline llama.cpp** (1.7–2.4×
  faster local inference) → directly servable via Retort's new `serving.backend: llamacpp`
  path, no oMLX arch gap. A strong dense-vs-MoE local coding probe distinct from the tested
  Qwen3.6-35B-A3B / Qwen3-Coder-Next-80B MoEs (also feeds the issue-#40 MoE-vs-dense question).
  Source: https://qwen.ai/blog?id=qwen3.6-27b — GGUF: https://huggingface.co/unsloth/Qwen3.6-27B-MTP-GGUF
- 2026-07-23 — **NVIDIA Nemotron-Cascade-2-30B-A3B** — 30B-total / 3B-active **hybrid
  Mamba-Transformer MoE**, NVIDIA Open Model License (permissive open weights + open training
  data). Explicitly coding-targeted: native function-calling + structured-JSON + FIM (trained on
  1.3M tool-calling samples), **87.2 LiveCodeBench v6** (vs Qwen3.5-35B-A3B 74.6), gold-tier
  IOI/ICPC 2025 claims. **Q4_K_M GGUF ≈ 24.5 GB → fits 64GB with big headroom**; community GGUFs
  ship (bartowski / mradermacher / freddm). First **NVIDIA-lineage** local candidate — a distinct
  architecture from the Qwen MoEs and a fresh dense-vs-hybrid probe. **Caveats:** (1) it's a March-2026
  release, not a last-cycle drop — it surfaced via current r/LocalLLaMA agentic-coding coverage, so
  judge priority accordingly; (2) the **hybrid Mamba-Transformer arch must be gate-probed for serving**
  — confirm `nemotron-h`/hybrid-SSM support in mainline llama.cpp (`serving.backend: llamacpp`) or oMLX
  before a full run (à la Laguna). Source: https://awesomeagents.ai/news/nvidia-nemotron-cascade-2-open-moe-30b/
  — GGUF: https://huggingface.co/bartowski/nvidia_Nemotron-Cascade-2-30B-A3B-GGUF

- 2026-07-28 — **Gemma 4 (31B dense / 26B MoE)** — Apache 2.0, Google's first family with
  **native function-calling + structured-JSON** (explicitly pitched for autonomous agents), 256K
  context, **80.0 LiveCodeBench**. **Q4 GGUF ≈ 18 GB → fits 64GB with enormous headroom** (a QAT
  4-bit build also ships). Serving is unblocked on both of retort's backends: **mainline llama.cpp
  supports it (MTP since b9549)** and MLX quants exist, so no arch gate-probe à la Laguna.
  First **Google-lineage** local candidate and the first *dense* 31B at this size class — a clean
  dense-vs-MoE partner to the Qwen3.6-27B entry above, and the only candidate here whose weights are
  small enough to leave room for a large draft model (feeds the §3 speculative-decoding lever).
  **Caveat, same as Nemotron:** this is an **April-2026 release, not a last-cycle drop** — it
  surfaced via current agentic-coding/local-LLM roundups and is simply a gap in this list rather
  than news; judge priority accordingly. It is also a *general* model with strong coding scores, not
  a coder-specialised one. Source: https://blog.google/innovation-and-ai/technology/developers-tools/gemma-4/
  — GGUF: https://huggingface.co/unsloth/gemma-4-31B-it-GGUF

- 2026-08-03 — **KAT-Coder-V2.5-Dev (Kwaipilot)** — *the strongest candidate this scan has found.*
  Apache 2.0, **35B total / 3B active MoE, post-trained directly on `Qwen3.6-35B-A3B`** — the exact
  base retort already serves in the hermes-lcm+35B stack — with a coding-specific SFT (127K examples)
  + RL recipe trained on 100K+ verifiable repo environments, explicitly to fix agentic pathologies
  (excessive parallel tool calls, content repetition). **SWE-bench Verified 69.40%**, Multilingual
  63.00%, Pro 45.96%, Terminal-Bench 2.1 41.02%; 262,144 native context (same as our 35B runs).
  bf16 is 70 GB → **4-bit ≈ 20–22 GB, fits 64GB with enormous headroom** (an NVFP4 build measures
  21.9 GB). GGUF ships (bartowski, mradermacher, plus APEX MoE-aware mixed-precision and an MTP
  build); **no mlx-community 4-bit quant yet** — but the arch is Qwen3.6-35B-A3B, which oMLX already
  serves, so `mlx_lm.convert` should be routine and **no Laguna-style arch gate-probe is needed on
  either backend**. **Why this is the highest-value local candidate on the list:** it is a *matched-
  base* comparison — same architecture, same size, same serving path, same context as a model
  already in `master.db`, with **post-training as the only variable**. That isolates "does agentic-
  coding post-training beat general post-training" from every confound the other candidates carry.
  Caveat: it thinks by default before responding (configurable) — record which mode was used, per
  the tuning-parameter rule. Released 2026-07-26.
  Source: https://www.marktechpost.com/2026/07/26/kwaikat-team-releases-kat-coder-v2-5-an-agentic-coding-model-trained-on-100000-verifiable-repository-environments/
  — weights: https://huggingface.co/Kwaipilot/KAT-Coder-V2.5-Dev
  — GGUF: https://huggingface.co/bartowski/Kwaipilot_KAT-Coder-V2.5-Dev-GGUF

- 2026-08-03 — **Bonsai 27B (PrismML)** — **not a new model: a 1-bit / ternary compression of
  Qwen3.6-27B** (the candidate two entries above), Apache 2.0, 262K context, released 2026-07-14.
  **3.9 GB at 1-bit / 5.9 GB ternary**, claiming 90% / 95% of full-precision quality. Listed here
  because it is a ready-made probe for the **quant-level-and-scheme lever in §3** rather than a new
  capability: paired against a stock 4-bit Qwen3.6-27B it measures quantization *directly*, with the
  weights and post-training held constant — the cleanest form of that comparison we could run. It is
  also the only entry small enough to leave ~58 GB free for a **large draft model**, which is exactly
  what the §3 speculative-decoding/MTP lever needs. **Gate-probe required before trusting it:** the
  build reportedly replaces ~75% of Qwen3.6-27B's attention with a *linear* mechanism, so it is not
  merely a requant — confirm mainline llama.cpp serves this GGUF *and* that tool-calling survives
  1-bit before scheduling a run (a model that emits malformed tool calls scores an indistinguishable
  false zero). Source: https://www.marktechpost.com/2026/07/14/prismml-releases-bonsai-27b-1-bit-and-ternary-builds-of-qwen3-6-27b-that-run-on-laptops-and-phones/
  — GGUF: https://huggingface.co/prism-ml/Bonsai-27B-gguf

- 2026-08-03 — **GLM-4.7-Flash (Zhipu / Z.ai)** — 30B total / 3B active MoE, open weights, 200K
  context, pitched by Zhipu specifically at *local* coding and agents. **SWE-bench Verified 59.2%**
  and **tau2-Bench 79.5%** (multi-step tool invocation) — the tool-calling number is what makes it
  worth a slot. **Q4 ≈ 18 GB → fits 64GB with enormous headroom**; GGUF and an Ollama library entry
  ship. First **Zhipu-lineage local candidate** (every GLM we have looked at so far — GLM-5.2 at
  744B-A40B, the leaked GLM-5.5 at >1T — is far too large to run here, so this is the only way that
  lineage enters the local leaderboard at all). **Caveat, stronger than the Nemotron/Gemma ones: this
  is a January-2026 release, roughly six months old — a gap in this list, not news.** It surfaced via
  current local-coding roundups where it is a standing recommendation. Judge priority accordingly:
  below KAT-Coder, which is both newer and a matched-base comparison. Confirm GLM-4.x MoE arch +
  tool-parser support on oMLX or mainline llama.cpp before committing to a run.
  Source: https://www.marktechpost.com/2026/01/20/zhipu-ai-releases-glm-4-7-flash-a-30b-a3b-moe-model-for-efficient-local-coding-and-agents/
  — weights: https://huggingface.co/zai-org/GLM-4.7-Flash

- 2026-08-04 — **North Mini Code 1.0 (Cohere Labs)** — Apache 2.0, **30B total / 3B active MoE**
  (128 experts, 8 active; sliding-window + global attention 3:1), **256K input / 64K output** context.
  Cohere's first developer-facing coding model, pitched squarely at agentic software engineering
  (sub-agent orchestration, code review, terminal work) with **native function-calling via the chat
  template + JSON-schema tool definitions** and interleaved thinking. **SWE-bench Verified 67.6%**,
  SWE-bench Pro 40.2%, Terminal-Bench v2 36%. **Q4 ≈ 18 GB → fits 64GB with enormous headroom**
  (unsloth GGUFs run 9 GB → BF16). First **Cohere-lineage** local candidate — a distinct training
  lineage from every Qwen-derived entry on this list, which makes it the natural *unrelated-base*
  counterpart to the KAT-Coder matched-base comparison above. Serving looks unblocked on both
  backends but the arch is new: `cohere2_moe` merged into mainline llama.cpp (PR #24260, first in
  build **b9626**), so `serving.backend: llamacpp` needs a build at or after that; MLX quants ship
  (an mxfp8 community build, with day-0 MLX support claimed) but **no `mlx-community` 4-bit yet** —
  confirm oMLX loads `cohere2_moe` before committing, or serve via llamacpp. **Caveat, same class as
  the Nemotron/Gemma/GLM entries: this is a 2026-06-09 release, not a last-cycle drop** — it is a gap
  in this list rather than news, surfaced via current local-coding roundups. Judge priority below
  KAT-Coder (newer, and matched-base) but above the general-purpose entries, since this one is
  coder-specialised and its tool-calling is native rather than inferred.
  Source: https://www.marktechpost.com/2026/06/11/meet-north-mini-code-coheres-30b-open-weight-mixture-of-experts-model-with-3b-active-parameters-for-agentic-coding/
  — weights: https://huggingface.co/CohereLabs/North-Mini-Code-1.0
  — GGUF: https://huggingface.co/unsloth/North-Mini-Code-1.0-GGUF

- 2026-08-07 — **BTL-3 (Bad Theory Labs)** — *a second matched-base probe, on the 27B this time.*
  Apache 2.0 **rank-32 PEFT LoRA adapter post-trained on `Qwen3.6-27B`** (pinned to base revision
  `6a9e13bd…`) explicitly for coding agents, repo work and structured tool use — single, sequential
  **and parallel** tool calls, with training aimed at recovering from failed tool results and at
  *stopping* when no action is needed. **BFCL v4 AST 88.5%, BFCL irrelevance 91.2%** (the
  don't-call-a-tool-you-don't-need metric, and the one that matters most for our agentic loop),
  **LiveCodeBench v6 88.1%**, HumanEval 95.12% pass@1 in thinking mode; 262,144 context, same as our
  35B/80B runs. **The adapter itself is 934 MB**, so merged-and-4-bit it is just the 27B base
  (~17 GB) — fits 64GB with enormous headroom; a "Compact edition" single 8.39 GB file (<2.5 bits
  per parameter) also ships for local inference. **Why it earns a slot:** exactly the KAT-Coder
  argument one size class down — same architecture, same context, same serving path as the
  Qwen3.6-27B candidate above, with **agentic post-training as the only variable** — and it pairs
  with KAT-Coder to ask whether that effect is size-dependent. **Serving caveat, and it is the real
  work here:** this is an *adapter*, not a model. Upstream ships Transformers/vLLM only; neither oMLX
  nor mainline llama.cpp serves a PEFT adapter usefully, so a run needs `merge_and_unload()` onto the
  base and then a fresh 4-bit convert — cheap, but it must happen before the cell, and the merged
  hash must be recorded like any other tuning parameter. Also verify the Compact edition's sub-2.5-bit
  quant does not break tool-call formatting (a malformed `<tool_call>` scores an indistinguishable
  false zero); prefer merging at 4-bit over trusting the Compact build for a headline number. Note
  the base, Qwen3.6-27B, is *itself* still untested here — run the base before or alongside, or the
  comparison has no control. Released 2026-07-26.
  Source: https://hackernoon.com/this-qwen-lora-adapter-is-built-for-autonomous-coding-agents
  — weights: https://huggingface.co/badtheorylabs/BTL-3

- 2026-08-07 — **Nanbeige4.2-3B (Nanbeige Lab / BOSS Zhipin)** — Apache 2.0, **4B total / ~3B
  non-embedding**, and by far the smallest thing on this list — a **looped transformer**: a 22-layer
  stack run twice with *shared* weights, so it does 44 layers of compute at 22 layers of memory.
  Pretrained from scratch on 28T tokens and post-trained for agents. **SWE-bench Verified 63.6%** —
  beating Qwen3.5-9B and Gemma4-12B, and within ~6 points of the 35B-A3B-derived KAT-Coder above at
  roughly a *tenth* the weights. 262,144 context; tool-calling supported (XML format recommended —
  **check Hermes' parser accepts that shape before a run**, it is the likeliest silent failure);
  configurable thinking mode, so record which was used. **~2–3 GB at 4-bit.** Serving is unblocked on
  both backends with **no arch gate-probe needed**: llama.cpp and Ollama are supported upstream, a
  bartowski GGUF ships, and — unusually for a new arch — an **`mlx-community/Nanbeige4.2-3B-OptiQ-4bit`
  quant already exists**, so oMLX is a straight load. **Two distinct reasons to want it:** (1) it is
  the first candidate small enough that the *whole* 64GB stays free, which makes it the natural
  **draft model** for the §3 speculative-decoding/MTP lever — the top speed lever, currently blocked
  on not having one; (2) as a subject in its own right it probes the far end of the size axis, where
  every local result so far sits at 27B–80B. Cheap to run and fast, so it costs little to find out.
  Released 2026-07-27; technical report arXiv:2607.22083.
  Source: https://arxiv.org/html/2607.22083
  — weights: https://huggingface.co/Nanbeige/Nanbeige4.2-3B
  — MLX 4-bit: https://huggingface.co/mlx-community/Nanbeige4.2-3B-OptiQ-4bit

- 2026-08-08 — **Devstral Small 2 / `Devstral-Small-2-24B-Instruct-2512` (Mistral)** — *the successor
  to the already-covered `Devstral-Small-2507`, and a different model, not a re-release.* Apache 2.0
  **24B dense**, 262K context, multimodal (image inputs), built with All Hands AI explicitly for
  code agents — exploring codebases, multi-file edits, tool-driven SWE loops. **SWE-bench Verified
  68.0%** (its 123B sibling Devstral 2 hits 72.2% but is far too large here). **Q4 ≈ 14 GB → fits
  64GB with enormous headroom**, the second-smallest entry on this list after Nanbeige. **Serving is
  the least-blocked of any candidate here:** Mistral arch + tool parser are mainline llama.cpp (the
  §"Serving backends" note already records that llamacpp *unblocks Devstral*), GGUFs ship from
  ggml-org / bartowski / unsloth / lmstudio-community, **and an `mlx-community/…-2512-4bit` exists**
  — so both retort backends are live paths. **Two caveats, both material:** (1) the mlx-community
  4-bit has an open discussion reporting a **tokenizer bug producing gibberish** — smoke-test its
  output *and* its `<tool_call>` formatting before trusting any number, or serve via llamacpp
  instead (a garbled tool call scores an indistinguishable false zero); (2) this is a **2025-12-09
  release, older than every gap entry already on this list** — it surfaced via current local-coding
  roundups that still call it the strongest non-Qwen local coder, so it is a gap here rather than
  news. Judge priority accordingly: below KAT-Coder and North Mini Code. **Why it still earns a
  slot:** every other entry on this list is a Qwen derivative or an MoE; this is the only *dense*,
  *Mistral-lineage*, coder-specialised candidate, which makes it the cleanest partner for the
  §3 **MoE-vs-dense** question — and §3 already notes the earlier Devstral attempt failed on the
  *wrong harness*, not the model, so this is unfinished business rather than a new idea.
  Source: https://mistral.ai/news/devstral-2-vibe-cli/
  — weights: https://huggingface.co/mistralai/Devstral-Small-2-24B-Instruct-2512
  — GGUF: https://huggingface.co/bartowski/mistralai_Devstral-Small-2-24B-Instruct-2512-GGUF
  — MLX 4-bit: https://huggingface.co/mlx-community/Devstral-Small-2-24B-Instruct-2512-4bit

- 2026-08-09 — **Qwen3.8-27B (Alibaba)** — **ANNOUNCED, WEIGHTS NOT YET PUBLISHED — do not schedule
  a run yet; re-check after 2026-08-10.** Listed here because it *corrects a standing note in this
  file*: the exclusion block below records Qwen3.8 as closed-weight, and that is now out of date.
  Alibaba announced Qwen3.8-Max (2.4T MoE) on **2026-08-03** and committed to publishing open weights
  for **both** Max and a new **Qwen3.8-27B** during the week of **2026-08-10**, on Hugging Face and
  ModelScope — the first time a Max-class Qwen goes open. The Max is hopelessly oversized here
  (~1.2 TB at 4-bit); the **27B is the entry that matters**, as the direct successor to the
  already-listed Qwen3.6-27B candidate and pitched at "Coding and Cowork". Third-party quant plans
  put it at **~17 GB at 4-bit → fits 64GB with enormous headroom**, consistent with a 27B-class model
  (predecessor is dense; 3.8's architecture is **not yet disclosed**). **Nothing else is confirmed
  yet** — no license (Qwen3.6-27B was Apache 2.0, but Alibaba has not named one for the 3.8 open
  releases), no context length, no tool-calling/agentic spec, no benchmarks, and **no HF repo**: the
  only Qwen3.8-27B repos that exist today are reserved placeholders that say so on the card
  (`huginnfork/Qwen3.8-27B-FP8`: "there are no weights in this repository yet"). **Why it is worth a
  slot the moment weights land:** it would be the *third* matched-base probe on this list — the same
  27B size class as the Qwen3.6-27B and BTL-3 entries above, but with a **generation change** rather
  than post-training as the variable, which is the one comparison KAT-Coder and BTL-3 cannot make.
  Verify at drop: license, dense-vs-MoE, that the arch is in mainline llama.cpp / oMLX (a new
  generation is exactly where a Laguna-style arch gate appears), and tool-call formatting.
  Source: https://www.latent.space/p/ainews-qwen-38-max24t-and-27b-new
  — specs/status roundup: https://www.yottalabs.ai/post/qwen-3-8-27b-specs-hardware-requirements-how-to-run-2026

- 2026-08-11 — **Muse Glimmer 30B (Meta Superintelligence Labs)** — *the first genuinely
  last-cycle drop this list has seen in a while: weights published **2026-08-10**, yesterday.*
  Apache 2.0, **30B dense** (a 28B text decoder + a 2B perception encoder — it is multimodal, and the
  vision half is dead weight for retort's text-only tasks), **131,072 default context, 262,144 max**
  — the same window as our 35B/80B runs. Distilled from Meta's larger **Muse Spark** by logit
  distillation in pre-training, then mid-trained on longer contexts and agent-heavy data, then
  post-trained with SFT + on-policy distillation + RL — i.e. it is *built* for agent loops rather than
  scoring well on them incidentally. Explicitly pitched at multi-step reasoning, **reliable tool use
  with precise schemas over extended workflows**, and *failure recovery*. **MCP Atlas 75.5** vs
  Gemma4-31B 54.2 and Qwen3.6-27B 62.5 — both of which are candidates already on this list, so it
  arrives with a direct head-to-head against two entries here; **SWE-bench Pro 51.2**. **~17 GB at
  4-bit (under 20 GB), fits 64GB with enormous headroom.**
  **Serving is unblocked on both backends and needs no Laguna-style arch gate-probe** — Meta shipped
  optimized llama.cpp, MLX and ExecuTorch integrations at launch, official GGUFs
  (`muse-glimmer-30B-kquant-17gb.gguf`) plus unsloth UD-Q2…Q8 builds, an Ollama entry, and an
  `mlx-community` 4-bit.
  **Three caveats, and the first is a live false-zero trap of exactly the kind CLAUDE.md exists for:**
  (1) **do NOT use the `meta-models` oQ4e MLX checkpoint** — it was quantized with oMLX v0.5.8.dev1,
  before the embed-norm fix (mlx-vlm#1839, landed in 0.5.8.dev3), and it **emits no function calls at
  all** (it plans the call, then `</think>` → `<|eot|>`) while decoding at 9–12 tok/s instead of 38.
  A retort cell on that checkpoint would score a clean, plausible zero with nothing in the archive
  saying why. Use **`mlx-community/Muse-Glimmer-30B-4bit`** on **oMLX ≥ 0.5.8.dev3**, and smoke-test a
  real `<tool_call>` before the grid. (2) Meta's **default sampling is temperature 1.0** / top_p 0.95 /
  top_k 64 — the precise unrecorded default that cost this project half its local reliability; set and
  verify it. (3) It has **configurable reasoning effort (low/medium/high/xhigh)** — record which was
  used, like KAT-Coder's thinking mode. **Why it earns a high slot:** it is the first **Meta-lineage**
  local candidate, and the first *distilled-from-a-frontier-sibling* one — a different axis from every
  entry above, which are all either Qwen derivatives, post-training probes on a shared base, or
  other-lineage from-scratch models. It is also a 30B dense at the same size class as the Qwen3.6-27B
  / Gemma 4 / BTL-3 entries, so it slots straight into the §3 MoE-vs-dense question with published
  head-to-heads against two of them already in hand.
  Source: https://research.meta.ai/blog/introducing-muse-glimmer-open-agentic-model
  — via: https://thenewstack.io/meta-glimmer-distillation-agents/ (user, 2026-08-11)
  — weights: https://huggingface.co/meta-models/Muse-Glimmer-30B
  — MLX 4-bit: https://huggingface.co/mlx-community/Muse-Glimmer-30B-4bit
  — GGUF: https://huggingface.co/unsloth/Muse-Glimmer-30B-GGUF
  — the broken-quant issue: https://github.com/jundot/omlx/issues/2589

- 2026-08-11 — **NVIDIA Nemotron 3.5 Lightning / `NVIDIA-Nemotron-3.5-Lightning-30B-A3B`** — *weights
  published **2026-08-11**, today; and the only candidate this list has ever seen that NVIDIA says was
  **trained for the Hermes Agent harness** — retort's exact agent.* **OpenMDW-1.1** ("fully open —
  weights, data, and recipes"), **30B total / 3B active hybrid MoE**: interleaved **Mamba-2 + MoE**
  layers with select Attention layers, **1M context** (four times the 262K our 35B/80B runs use).
  Pitched at always-on agents doing high-volume specialized tasks: **up to 4× the output speed of
  similar-sized models**, and **PinchBench 86% while completing 10,000 tasks 30% faster than
  Qwen3.6-35B** — i.e. NVIDIA's own headline comparison is against **the exact model in our
  hermes-lcm+35B stack**, at matching accuracy. Tool-calling is native and, usefully, the deployment
  docs specify the **`qwen3_coder` tool-call parser** — the same parser family our 35B/80B cells
  already run through. **~17 GB at 4-bit → fits 64GB with enormous headroom** (NVIDIA's own checkpoint
  is **NVFP4**, W4A16 weights / FP8 activations; a BF16 checkpoint also ships).
  **Serving is the whole risk here, and it is a Laguna-class gate — probe before scheduling anything.**
  NVFP4 is a Blackwell/Hopper CUDA format and is **not servable on this Mac**, so a run needs either a
  community GGUF or an MLX convert from BF16, and **neither exists yet**. Worse, the arch is
  `nemotron-h`-MoE, and mainline llama.cpp has an **open, unresolved loading bug on the sibling
  `Nemotron-3-Nano-30B-A3B`** — `GGML_ASSERT(d_inner % (n_group*n_embd) == 0)` at
  `mamba-base.cpp:173`, filed 2026-03-15 and still `bug-unconfirmed` with no linked PR. That is the
  same "arch unmerged upstream" blocker that stopped Laguna XS 2.1, and it means the **already-listed
  Nemotron-Cascade-2-30B-A3B entry above shares this gate** — one probe settles both. Confirm oMLX
  handles interleaved Mamba-2 + MoE, or that a working GGUF lands, before committing a cell.
  **Two further caveats:** (1) NVIDIA's recommended sampling is **temperature 1.0 / top_p 0.95** —
  precisely the unrecorded default that cost this project half its local reliability; set and verify
  it per CLAUDE.md rather than inheriting it. (2) The headline speed numbers are NVIDIA's own, on
  NVIDIA GPUs at NVFP4; nothing about 4× transfers to oMLX/Metal at 4-bit, so treat throughput as
  unmeasured here. **Why it earns a high slot anyway:** it is the first candidate whose *vendor*
  targeted our agent harness, its headline benchmark is a direct head-to-head with our incumbent 35B,
  and a **`…-30B-A3B-DSpark` speculative-decoding variant ships alongside it** — which makes it the
  only entry that arrives with a matched draft model in hand, feeding §3's speculative-decoding/MTP
  lever, the top speed lever and currently blocked on exactly that.
  Source: https://developer.nvidia.com/blog/nvidia-nemotron-3-5-lightning-delivers-fast-accurate-specialized-task-execution-for-long-running-agents/
  — via: https://thenewstack.io/nvidia-nemotron-lightning-switchyard/ (user, 2026-08-11)
  — weights (NVFP4): https://huggingface.co/nvidia/NVIDIA-Nemotron-3.5-Lightning-30B-A3B-NVFP4
  — the llama.cpp hybrid-Mamba blocker: https://github.com/ggml-org/llama.cpp/issues/20570

  *(**NeMo Switchyard**, announced in the same release, is **not a model** — it is an open-source
  routing library that picks a model per request mid-task, claiming frontier-level completion at ~⅓
  the cost of Opus 4.8 alone. It is out of scope for this candidate list, but it is a
  `harness_config`-level idea and belongs next to the §"harness maturity" side-branch above if
  cloud-orchestration work resumes. Source:
  https://blogs.nvidia.com/blog/nemotron-lightning-switchyard-rtx-dgx/)*

- 2026-08-13 — **LFM2.5-2.6B (Liquid AI)** — *the smallest entry on this list, and a **borderline
  admit**: agentic and tool-calling native, but explicitly **not** coding-specialised.* Published
  **2026-08-04**, inside this scan's window. **2.69B total** (30 layers: 22 double-gated short-conv
  blocks + 8 GQA — a Liquid hybrid-conv arch, unlike every transformer/Mamba/MoE entry above),
  trained on 34T tokens, **131,072 context**, 128K vocab. **~1.5–2 GB at 4-bit** — it leaves
  essentially the entire 64GB free. Pitched squarely at on-device agents that "plan, call tools and
  work through multi-step tasks", with **day-one llama.cpp / MLX / vLLM / SGLang / ONNX support and
  official GGUF + MLX builds from Liquid themselves** — so **no arch gate-probe is needed on either
  retort backend**, unusually for a new architecture. Fastest thing measured in its class: **220
  tok/s decode on an M5 Max**. **Why it is only a borderline admit, stated plainly:** Liquid's own
  post concedes "larger models keep an edge" on coding, and its **LiveCodeBench v6 is 59.41%** —
  against 88.1% for the already-listed BTL-3 and 80.0% for Gemma 4. It also does **not** ship under
  Apache 2.0 but under Liquid's own **`lfm1.0` open licence** — read it before use rather than
  assuming permissive terms. **Where it could still earn a cell:** the §3 speculative-decoding/MTP
  lever wants a draft model, and this is the smallest, fastest candidate with a first-party MLX
  build. **But do not assume it can serve as one** — speculative decoding requires a draft sharing
  the target's tokenizer/vocabulary, and this is a 128K Liquid vocab, not Qwen's; verify vocab
  compatibility before treating it as a draft for the 35B/80B, or the lever stays blocked regardless.
  As a subject in its own right it is largely dominated by the already-listed **Nanbeige4.2-3B**
  (4B, SWE-bench Verified 63.6%, and an `mlx-community` 4-bit already shipping), which occupies the
  same far-end-of-the-size-axis slot with better coding numbers — so judge priority **below
  Nanbeige** and below every coder-specialised entry. Listed rather than excluded because it is
  genuinely last-cycle, its tool-calling is native rather than inferred, and its serving path is the
  least blocked of anything here.
  Source: https://www.liquid.ai/blog/lfm2-5-2-6b
  — via: https://www.marktechpost.com/2026/08/06/liquid-ai-lfm2-5-2-6b-on-device-agentic-model/
  — weights: https://huggingface.co/LiquidAI/LFM2.5-2.6B
  — GGUF: https://huggingface.co/LiquidAI/LFM2.5-2.6B-GGUF

- 2026-08-14 — **Macaron-V1-Tall (Mind Lab)** — *a third matched-base probe on the exact 35B in our
  stack, and the only one that changes the **serving topology** rather than the post-training recipe.*
  **MIT licence**, **50B total = a frozen `Qwen3.6-35B-A3B` base + four 3.7B LoRA specialists**
  (Chat, Agent, **Coding**, GenUI) under a **Mixture-of-LoRA (MoL)** design, **262,144 context** — the
  same base, same context and same serving path as the hermes-lcm+35B stack already in `master.db`.
  An **L0 router picks one specialist per user turn** and the conversation then stays on that branch;
  the pitch is continual learning (adapters added/updated without retraining the base). Evaluated on
  SWE-Verified, DeepSWE, SWE Atlas QnA and Terminal-Bench 2.1, though **Mind Lab's own write-up names
  coding as the area still needing work** — treat the coding numbers as unproven rather than a
  headline. **~25–28 GB at 4-bit with all four adapters resident (~20–22 GB with only the Coding LoRA
  merged) → fits 64GB with plenty of headroom.**
  **Serving is the real work, and it is the BTL-3 problem one size up.** Upstream ships **vLLM /
  SGLang / Transformers only**, and the L0 routing depends on their *native multi-LoRA* support —
  **neither oMLX nor mainline llama.cpp routes multiple adapters at inference time**. The HF card
  links community quantizations (llama.cpp / Ollama / LM Studio class); **no `mlx-community` 4-bit is
  confirmed**. So a retort cell realistically means `merge_and_unload()`-ing the **Coding** LoRA onto
  the base and converting to 4-bit — recording the merged hash like any other tuning parameter — and
  that **measures the adapter, not the MoL router**, which is the interesting half. Say which was run.
  **Why it earns a slot:** it is the cleanest *architecture-level* variable this list has — same base,
  same context, same serving path as an incumbent result, with **adapter composition** as the change,
  so it pairs with KAT-Coder (post-training on the same 35B) and BTL-3 (a single LoRA on the 27B) to
  ask whether adapters or full post-training buy more. **Caveats:** (1) verify the merged model still
  emits well-formed `<tool_call>` — the card documents "tool use" but no explicit tool-call format, and
  a malformed call scores an indistinguishable false zero; (2) dates disagree — Mind Lab's blog says
  **2026-07-21**, the arXiv paper was submitted **2026-08-11**, so treat it as recent-but-not-fresh;
  (3) its 748B GLM-5.2-based sibling **Macaron-V1-Venti** is hopelessly oversized here — Tall is the
  only variant in scope.
  Source: https://macaron.im/mindlab/research/introducing-macaron-v1
  — paper: https://arxiv.org/abs/2608.09819
  — weights: https://huggingface.co/mindlab-research/Macaron-V1-Tall

- 2026-08-14 — **Mellum2 (JetBrains)** — *a borderline admit like LFM2.5, but it is the only candidate
  here whose vendor documents our **exact tool-call parser**.* Apache 2.0, **12B total / 2.5B active
  MoE** (8 of 64 experts per token, GQA + sliding-window attention, 28 layers), **131,072 context**,
  trained from scratch on natural language and code. **~7 GB at 4-bit** — second-smallest entry after
  LFM2.5/Nanbeige, so essentially the whole 64GB stays free. **vLLM deployment supports tool-calling
  via the `hermes` parser** — the same parser family our 35B/80B cells run through — and it ships an
  **MTP head for speculative decoding**, which is the §3 speed lever directly. **Why it is only
  borderline, stated plainly:** JetBrains positions it as a *focal* model — a fast sub-agent inside a
  larger pipeline, explicitly not a standalone frontier replacement — and the coding numbers say the
  same thing: **LiveCodeBench v6 37.2** against 88.1 for BTL-3 and 59.4 for the already-borderline
  LFM2.5, with **BFCL v3 66.3** on tool use (EvalPlus 78.4 / MultiPL-E 67.1 are healthier, but those
  are single-shot generation, not agent loops). On a retort task it would likely score low as a
  *subject*. **Where it could still earn a cell:** the MTP head plus a 7 GB footprint make it the best
  **draft-model** candidate this list has produced — better-founded than LFM2.5, whose Liquid vocab
  almost certainly cannot pair with the Qwen targets. **Verify vocab/tokenizer compatibility with the
  35B/80B before treating it as a draft**, exactly as for LFM2.5; trained from scratch means its vocab
  is its own, so this is a real gate, not a formality. **Serving caveat:** only vLLM + Transformers are
  documented — **no GGUF, MLX or Ollama build is confirmed**, so both retort backends need a
  gate-probe (or a convert) before a cell, unlike most entries here. **Caveat on freshness: this is a
  2026-06-01 release, not a last-cycle drop** — it surfaced via a current state-of-open-coding-models
  roundup, so it is a gap in this list rather than news. First **JetBrains-lineage** candidate.
  Source: https://www.marktechpost.com/2026/06/02/jetbrains-releases-mellum2-a-12b-moe-model-for-fast-specialized-tasks-in-multi-model-ai-pipelines/
  — via: https://pub.towardsai.net/the-state-of-open-coding-ai-models-in-august-2026-b0858d798bda

- 2026-08-15 — **Qwen3.8-27B — WEIGHTS ARE NOW PUBLISHED (2026-08-14).** *This supersedes the
  2026-08-09 placeholder entry above, which said "ANNOUNCED, WEIGHTS NOT YET PUBLISHED — re-check
  after 2026-08-10"; it is the same model, now actually runnable, not a second candidate.* Alibaba
  published `Qwen/Qwen3.8-27B` on **2026-08-14 (15:00 UTC)** under **Apache 2.0** — the licence the
  placeholder could not confirm — and the other unknowns now resolve as follows. **27B dense, 64
  layers, hybrid attention (Gated DeltaNet + Gated Attention)**, **262,144 native context extensible
  to 1M via YaRN** — the same window as our 35B/80B runs. It is **multimodal** (text/image/video);
  as with Muse Glimmer the vision half is dead weight for retort's text-only tasks. **~17–19 GB at
  4-bit → fits 64GB with enormous headroom** (the BF16 repo is 55.6 GB).
  **The coding numbers are the reason this jumps the queue: Terminal-Bench 2.1 73.0 and SWE-bench Pro
  61.7.** Every coder-specialised entry on this list is far below that on the same benchmarks —
  KAT-Coder 41.02 and North Mini Code 36 on Terminal-Bench, Muse Glimmer 51.2 on SWE-bench Pro — so
  on published figures this is the strongest local candidate the scan has found, and it is a
  *general* model beating the specialists. (Agentic: CoWorkBench 70.7, OSWorld 84.3.) Tool-calling is
  first-class: **developer-role support for agentic harnesses and explicitly improved nested-object
  tool-argument parsing**.
  **Serving looks unblocked on both backends, with one caveat that is a live false-zero trap.**
  `mlx-community/Qwen3.8-27B-4bit` and `-8bit` ship, plus an lmstudio-community MLX 4-bit and unsloth
  GGUFs (Dynamic V3.0 preview, 2-bit → BF16). **But the MLX build was converted with `mlx-vlm` 0.6.8**
  — exactly the class of checkpoint that produced the Muse Glimmer failure two entries up, where a
  VLM-converted quant emitted **no function calls at all** while scoring a clean, plausible zero. Smoke-test
  a real `<tool_call>` on the specific quant before any grid. For `serving.backend: llamacpp`, Gated
  DeltaNet needs **very recent** llama.cpp operators — pin and verify the build.
  **Two more tuning parameters to record per CLAUDE.md:** (1) thinking is **on by default** with a
  `reasoning_effort` knob (`xhigh`/`medium`/`low`/`none`) — record which was used, as for KAT-Coder;
  (2) Qwen's recommended sampling is **temperature 1.0 / top_p 0.95 / top_k 20 in thinking mode**
  (0.7 / 0.80 / 20 for direct) — the precise unrecorded default that cost this project half its local
  reliability. Set and verify it rather than inheriting it.
  **Why it earns the top slot the moment it is smoke-tested:** it is the third matched-size 27B probe
  here, but the only one where the variable is a **generation change** on the same size class rather
  than post-training (the comparison KAT-Coder and BTL-3 structurally cannot make) — and its
  predecessor Qwen3.6-27B is itself still untested, so running both gives that comparison its control.
  Source: https://thenewstack.io/qwen38-27b-local-inference/
  — weights: https://huggingface.co/Qwen/Qwen3.8-27B
  — MLX 4-bit: https://huggingface.co/mlx-community/Qwen3.8-27B-4bit
  — GGUF: https://huggingface.co/unsloth/Qwen3.8-27B-GGUF
  — run/quant notes: https://unsloth.ai/docs/models/qwen3.8

- 2026-08-17 — **Agents-A1 (InternScience)** — *a borderline admit in the Mellum2/LFM2.5 class: a
  35B agentic model that fits easily and speaks our exact tool-call dialect, but coding is explicitly
  **not** what it was post-trained for.* Apache 2.0, **35.11B total / ~3B active MoE** on the
  `qwen3_5_moe` architecture (i.e. a **Qwen3.5** MoE base, *not* the Qwen3.6-35B-A3B our stack serves —
  so it is a sibling-generation lineage, **not** a matched-base probe), **262,144 context** — the same
  window as our 35B/80B runs. Multimodal, with a `--language-model-only` flag that skips the vision
  encoder and saves KV cache (use it; the vision half is dead weight for retort's text-only tasks).
  Trained by three-stage full-domain SFT + **multi-teacher on-policy distillation** across Long-horizon
  Search, Engineering, Scientific Research, Instruction Following and Tool-calling. **~20–22 GB at
  4-bit → fits 64GB with enormous headroom.** The deployment docs specify the **`qwen3_coder` tool-call
  parser** — the same parser family our 35B/80B cells already run through, which is the single strongest
  practical argument for a cell here.
  **Why it is only borderline, stated plainly: it does not report SWE-bench at all.** Its headline
  results are Seal-0 56.4, BrowseComp 75.5, GAIA 96.0, IFBench 80.6 — search, science and
  instruction-following, not repository coding. The one coding-adjacent number is **SciCode 44.33**,
  and the *plain* Qwen3.6-35B-A3B already in `master.db` scores **73.4 SWE-bench Verified**, so on
  published figures there is no reason to expect this to beat our incumbent as a coder.
  **Where it could still earn a cell — and this is the actual reason to list it:** it is the mirror
  image of the KAT-Coder probe. KAT-Coder asks "does *coding* post-training on a 35B-A3B base beat
  general post-training"; Agents-A1 asks the control question — **what does heavy *non-coding* agentic
  post-training do to coding on a comparable base?** A regression here would be as informative as a
  gain, and it is cheap to find out. Judge priority **below every coder-specialised entry** and below
  Nanbeige; run it only once the matched-base probes (KAT-Coder, BTL-3, Macaron) have landed and there
  is something to compare against.
  **Serving caveat, and it is real work:** upstream ships **BF16 safetensors with vLLM / SGLang only** —
  **no GGUF and no `mlx-community` build is confirmed** (HF's quantizations widget lists community
  quants, but sources conflict and none were verifiable at scan time). A cell needs a 4-bit convert, and
  the `qwen3_5_moe` arch plus the multimodal wrapper must be gate-probed on oMLX or mainline llama.cpp
  first — the vision half is exactly where a VLM-converted quant broke tool-calling on Muse Glimmer and
  Qwen3.8-27B above, so smoke-test a real `<tool_call>` on whatever quant is produced before any grid.
  **Caveat on freshness: this is a 2026-06-26 release (a 4B variant followed 2026-07-14), not a
  last-cycle drop** — it surfaced via current agentic-model coverage, so it is a gap in this list rather
  than news. First **InternScience / Shanghai-AI-Lab-lineage** candidate.
  Source: https://internscience.github.io/Agents-A1/
  — paper: https://arxiv.org/pdf/2606.30616
  — weights: https://huggingface.co/InternScience/Agents-A1

- 2026-08-18 — **Granite 4.1 30B (IBM)** — *a borderline admit in the Mellum2/Agents-A1 class, but with
  the **least-blocked serving path of any candidate on this list** and the first **IBM-lineage** entry.*
  Apache 2.0, **30B dense decoder-only** (note: unlike Granite 4.0, the 4.1 language family is *dense*,
  not the hybrid Mamba-2/transformer arch — so it carries **none** of the Nemotron/Laguna-style arch
  gate risk), 128K production context with a 512K extension (unsloth's local guide recommends running
  at **131,072**, the same class as our other candidates). **~17–18 GB at 4-bit → fits 64GB with
  enormous headroom.** IBM's own framing names **tool calling and coding** as core use cases and calls
  the 30B the variant "best for … agentic tool-calling use cases"; **BFCL v3 73.68** on the 30B — the
  highest tool-calling number of any borderline entry here (Mellum2 66.3, Granite's own 8B 68.27).
  **Serving is a straight load on both retort backends, with no gate-probe and no convert:** IBM ships
  **official GGUFs** (`ibm-granite/granite-4.1-30b-GGUF`, plus unsloth builds), the Granite arch is in
  mainline llama.cpp, **and `mlx-community/granite-4.1-30b-4bit` already exists** — the only candidate
  on this list where both backends are confirmed-live with a first-party quant. Its recommended
  sampling is also **temperature 0.0 / top_p 1.0 / top_k 0**, i.e. it is the one entry whose vendor
  default is *not* the temp-1.0 trap that cost this project half its local reliability (record and
  verify it anyway, per CLAUDE.md).
  **Why it is only borderline, stated plainly: there is no agentic-coding evidence.** IBM publishes
  **HumanEval 88.41–89.63 and MBPP 83–85** for the 30B — single-shot generation, not repo work — and
  reports **no SWE-bench, no Terminal-Bench and no LiveCodeBench** at all. It is a *general enterprise*
  family with no coder-specialised variant, and IBM deliberately chose predictable latency over
  reasoning, so these are **non-reasoning** models: on published figures there is no reason to expect it
  to beat the coder-specialised entries above, or our incumbent 35B, as a subject.
  **Caveat on freshness: this is a 2026-04-29 release, older than most gap entries here** — it surfaced
  via current open-weight comparison coverage (Granite 4.1 vs Gemma 4), so it is a gap in this list
  rather than news. Judge priority **below every coder-specialised entry and below Nanbeige**, alongside
  Mellum2 and Agents-A1. **Where it could still earn a cell:** it is the cheapest possible probe on this
  list — nothing to convert, nothing to gate-probe, no thinking-mode or temperature ambiguity — which
  makes it a useful *control* for whether "strong tool-calling + strong HumanEval, zero agentic-coding
  post-training" is enough to pass a retort task, and it adds a fifth vendor lineage (IBM) to a
  candidate pool that is still mostly Qwen derivatives.
  Source: https://research.ibm.com/blog/granite-4-1-ai-foundation-models
  — via: https://www.aimadetools.com/blog/granite-4-1-vs-gemma-4/
  — benchmarks: https://www.creativeainews.com/articles/ibm-granite-4-1-open-llm-512k-context-coding/
  — GGUF (official): https://huggingface.co/ibm-granite/granite-4.1-30b-GGUF
  — MLX 4-bit: https://huggingface.co/mlx-community/granite-4.1-30b-4bit
  — run notes: https://unsloth.ai/docs/models/ibm-granite-4.1

- 2026-08-22 — **Ornith-1.5-35B-A3B (Ornith / DeepReinforce)** — *a genuinely last-cycle drop (weights
  **2026-08-19/20**) with the least-blocked serving path on this list and the strongest published
  agentic-coding numbers of anything that fits 64GB.* **MIT licence**, **35B total / ~3B active MoE on a
  Qwen3.5 MoE base** (`qwen3_5_moe`), **262,144 native context** extensible to ~1M via YaRN — the same
  window as our 35B/80B runs. Third generation of a self-scaffolding RL recipe in which the model
  proposes its own scaffold and then a solution, with reward flowing back to both stages — i.e. the
  harness is *learned*, not fixed, which is an unusual thing to point at a harness-measuring project.
  **SWE-bench Verified 80.1, Terminal-Bench 2.1 74.8** (vendor-reported). Both beat every other entry on
  this list on the same benchmarks — the current leader here, Qwen3.8-27B, reports Terminal-Bench 73.0,
  and the coder-specialised entries are far below (KAT-Coder 41.02, North Mini Code 36). Ornith's own
  card claims it "significantly outperforms Qwen 3.6-35B across all coding and agentic benchmarks" —
  i.e. its headline comparison is against **the exact model in our hermes-lcm+35B stack**.
  **~19–21 GB at 4-bit → fits 64GB with enormous headroom** (the predecessor Ornith-1.0-35B ships a
  21.2 GB Q4_K_M).
  **Serving is a straight load on both backends, with no gate-probe and no convert — the only entry
  besides Granite 4.1 where that is true, and this one is first-party on *both* formats.** Ornith
  published day-one **`ornith-ai/Ornith-1.5-35B-A3B-MLX-4bit`** (plus 6/8-bit) **and**
  `ornith-ai/Ornith-1.5-35B-A3B-GGUF`, with bartowski/AtomicChat mirrors and an APEX-MTP GGUF. Tool
  calling is native, with the **`qwen3_xml` parser (`qwen3_coder` on SGLang)** — the same parser family
  our 35B/80B cells already run through. Usefully, a working first-party MLX build of a `qwen3_5_moe`
  model **also settles the oMLX arch question the Agents-A1 entry above flags** — one load probe covers
  both. **Three caveats.** (1) **The numbers are vendor-reported and at least one independent run
  contradicts them** (DeepSWE 22.0 against a much higher claim) — treat the 80.1/74.8 as a reason to
  run it, not as a result. (2) Two tuning parameters to record per CLAUDE.md: recommended sampling is
  **temperature 0.6 / top_p 0.95 / top_k 20**, but the card says **temperature 1.0 for benchmark
  reproduction** — the precise unrecorded default that cost this project half its local reliability, so
  set and verify one deliberately and say which; and reasoning is on, returned in a separate
  `reasoning_content` field, so record the mode as for KAT-Coder and Qwen3.8-27B. (3) Smoke-test a real
  `<tool_call>` on the specific 4-bit MLX quant before any grid, as for every entry here.
  **Why it earns the top slot alongside Qwen3.8-27B:** it is the only candidate that is *both*
  last-cycle *and* zero-friction to serve, it is a 35B-A3B at exactly our incumbent's size class and
  context (so the comparison is like-for-like on everything but the base generation and post-training),
  and the self-scaffolding recipe makes it the one model whose pitch is about the harness — the thing
  retort measures. **A second variant is worth a cell too: `Ornith-1.5-9B` (dense, SWE-bench Verified
  71.8, Terminal-Bench 58.3, ~5–6 GB at 4-bit, first-party MLX 4-bit + GGUF)** — it beats the already-
  listed Nanbeige4.2-3B (63.6) at the far end of the size axis and leaves ~58 GB free, which is what
  the §3 speculative-decoding lever wants; its vocab is Ornith/Qwen-lineage, so unlike LFM2.5 and
  Mellum2 it is the first small entry with a *plausible* draft-model pairing for the Qwen targets —
  verify tokenizer compatibility before assuming it. *(Predecessor **Ornith-1.0**, 2026-06-25, MIT,
  also fits — 9B dense, **31B dense on a Gemma 4 base**, 35B MoE, 397B MoE; the 31B is the only
  matched-base probe available on the already-listed Gemma 4 candidate. Run 1.5 first; 1.0 is a
  fallback if 1.5's numbers do not survive contact.)*
  Source: https://ornith.ai/ornith_1_0.html
  — 1.5 coverage: https://www.explainx.ai/blog/ornith-1-5-self-improving-open-weight-model-august-2026
  — weights: https://huggingface.co/ornith-ai/Ornith-1.5-35B-A3B
  — MLX 4-bit (first-party): https://huggingface.co/ornith-ai/Ornith-1.5-35B-A3B-MLX-4bit
  — GGUF (first-party): https://huggingface.co/ornith-ai/Ornith-1.5-35B-A3B-GGUF

- 2026-08-26 — **Granite 4.2 30B (IBM)** — *a genuinely last-cycle drop (weights **2026-08-25**,
  yesterday) and, unusually for this list, a **matched-base probe on a candidate already sitting in
  it**: it is post-trained from the `Granite-4.1-30B-Base` of the 2026-08-18 entry above.* Apache 2.0,
  **30B dense decoder-only** (64 layers, GQA, 32 heads, 4096 embedding — same shape as 4.1, so it
  carries **none** of the Nemotron/Laguna hybrid-arch gate risk), **128K native context extensible to
  512K**. **~17–18 GB at 4-bit → fits 64GB with enormous headroom.**
  **What 4.2 adds is exactly what the 4.1 entry above was marked down for.** That entry's stated
  weakness was "there is no agentic-coding evidence — no SWE-bench, no Terminal-Bench, no
  LiveCodeBench at all". 4.2 is IBM's first *reasoning* Granite family (thinking / non-thinking /
  low-effort switch, `<think>…</think>`), post-trained SFT → foundational RL → **an agentic-RL block
  run only on the 8B and 30B** that trains the model inside real SWE, terminal and web-search
  environments, plus a second 30B-only SFT phase upsampling agentic/SWE/coding data and 1T tokens of
  synthetic code (CodeAlchemy). It now reports numbers: **SWE-bench Verified 57.0, Terminal-Bench 2.1
  29.24** (RULER-128K 81.38, AIME25 89.17, GPQA 66.41). Tool calling is native and reasoning-integrated
  — the model reasons about *which* tool and why before emitting an **OpenAI-format** function call —
  and IBM says it is meant as the backbone for agentic coding tools "out of the box" with popular
  harnesses.
  **Serving is a straight load on both retort backends with no gate-probe and no convert** — even
  better provisioned than the 4.1 entry: **first-party `ibm-granite/granite-4.2-30b-GGUF`** plus
  bartowski and lmstudio-community GGUFs, and **`lmstudio-community/granite-4.2-30b-MLX-4bit`** (6/8-bit
  and an mxfp8 build too). No `mlx-community` 4-bit yet, but the lmstudio MLX build is a direct oMLX
  load. (IBM's own mxfp4/nvfp4 checkpoints are CUDA formats — ignore them here.)
  **Two caveats.** (1) **The recommended sampling flipped from 4.1's and it is now the trap:** 4.1's
  vendor default was temperature 0.0 / top_p 1.0 — the one entry on this list *not* carrying the
  temp-1.0 default. 4.2 recommends **temperature 1.0 / top_p 0.95**, precisely the unrecorded default
  that cost this project half its local reliability. Set and verify it deliberately per CLAUDE.md, and
  do not carry 4.1's settings across. Also note `max_new_tokens` guidance differs by mode (8192
  thinking / 2048 non-thinking) — 2048 is far too small for an agent turn. (2) Record the thinking mode
  as for KAT-Coder / Qwen3.8-27B, and smoke-test a real tool call on the specific quant first.
  **Where it sits:** the coding numbers are *middling* against the leaders here — Ornith-1.5 claims
  SWE-bench Verified 80.1 / Terminal-Bench 74.8 and Qwen3.8-27B 73.0 on Terminal-Bench, so 57.0/29.24
  is not a headline. **But it is the cheapest and cleanest matched-base pair on the whole list**: same
  architecture, same size, same first-party serving path, same box, with **reasoning + agentic RL as
  the only variable** against a base already recorded here — and it costs nothing to convert or
  gate-probe. Run it *with* 4.1 or the pair has no control; **it supersedes 4.1 as the Granite entry to
  run first**, and the pair is the same question KAT-Coder / BTL-3 / Macaron ask on Qwen bases, asked on
  an IBM one.
  Source: https://research.ibm.com/blog/introducing-granite-4-2
  — via: https://thenewstack.io/ibm-granite-reasoning-models/ (The New Stack, 2026-08-25)
  — benchmarks: https://www.unite.ai/ibms-granite-4-2-models-learn-to-think-and-act-inside-environments/
  — weights: https://huggingface.co/ibm-granite/granite-4.2-30b
  — GGUF (official): https://huggingface.co/ibm-granite/granite-4.2-30b-GGUF
  — MLX 4-bit: https://huggingface.co/lmstudio-community/granite-4.2-30b-MLX-4bit

- 2026-08-26 — **Apodex 1.1 mini (Apodex)** — *a genuinely last-cycle drop (weights **2026-08-24**) and
  a borderline admit in the exact Agents-A1 class: a 35B agentic model that fits easily and speaks our
  **exact tool-call parser**, but coding is not what it was built for.* Apache 2.0, **~35B total / ~3B
  active MoE on a `Qwen3.5-35B-A3B` base** — a sibling-generation lineage, **not** a matched-base probe
  on the Qwen3.6-35B-A3B our stack serves — **262,144 context**, the same window as our 35B/80B runs.
  (The HF card calls it "36B dense" while naming a `-35B-A3B` MoE base; treat the dense claim as a card
  error and **confirm the config before sizing a run**.) Trained by "Agentic Coordination Scaling" —
  decomposing long-horizon tasks, delegating parallel work, integrating async results and replanning —
  and shipped with its own `FrontierAgent` harness (File / Search / Code / Agent Team).
  **~20–22 GB at 4-bit → fits 64GB with enormous headroom.**
  **The single strongest practical argument for a cell:** deployment docs specify the **`qwen3_coder`
  tool-call parser** (with the `qwen3` reasoning parser), the same parser family our 35B/80B cells
  already run through, and it emits the `<function=…><parameter=…>` shape natively.
  **Why it is only borderline, stated plainly: it reports no coding benchmark at all.** Its headline
  numbers are deep-research and professional work — APEX-Agent 27.7 (38.5 in Agent Team), GDPVal 78.8,
  FrontierFinance 50.2/54.3, FrontierScience-Research 63.3 — with coding named only in a list of
  domains. The plain Qwen3.6-35B-A3B already in `master.db` scores **73.4 SWE-bench Verified**, so on
  published figures there is no reason to expect this to beat our incumbent as a coder.
  **Where it could still earn a cell:** it is a *second* instance of the Agents-A1 control question —
  what does heavy **non-coding** agentic post-training do to coding on a comparable base — and unlike
  Agents-A1 it is post-trained for *multi-agent coordination and replanning* specifically, which is the
  harness-shaped variable retort exists to measure. Run the two together or neither; a regression in
  both would be a finding.
  **Serving caveat, same as Agents-A1 and it is real work:** upstream documents **vLLM / SGLang only**
  (with TP=8 recommended, i.e. nothing about single-box Metal), and **no GGUF and no MLX build is
  confirmed** — a cell needs a 4-bit convert, and `qwen3_5_moe` must be gate-probed on oMLX first.
  *(That probe is shared: the Ornith-1.5 entry above ships a first-party `qwen3_5_moe` MLX 4-bit, so
  loading it settles this arch for Agents-A1 and Apodex too — do that one first.)* Recommended sampling
  is **temperature 1.0 / top_p 0.95 / repetition_penalty 1.05** — the temp-1.0 trap again; set and
  verify it per CLAUDE.md. Reasoning is on via the Qwen3.5 chat template — record the mode.
  Judge priority **below every coder-specialised entry and below Nanbeige**, alongside Agents-A1,
  Mellum2 and Granite 4.1. First **Apodex-lineage** candidate.
  Source: https://www.apodex.com/blog/apodex-1.1-scaling-agentic-intelligence-for-complex-work
  — paper: https://arxiv.org/abs/2608.23283
  — weights: https://huggingface.co/apodex/Apodex-1.1-mini

- 2026-08-26 — **JetBrains Junie Local (2026-08-24) — NOT a new model; third-party evidence about two
  entries already on this list, and about this exact box.** JetBrains shipped a fully offline Junie
  that runs **`Qwen3.6-27B` at 4-bit under MLX**, tuned against its own agent loop, and its stated
  requirement is **Apple Silicon M5 + macOS 26 + 64 GB RAM** (~20 GB download, ~40 GB disk) — the same
  hardware class retort runs on, which makes this the first outside datapoint on a candidate here at
  our own configuration. **No weights were published** (only agent-loop changes and an int8-prefill
  patch to `mlx-vlm`), so it is not a candidate itself.
  **Why it matters for the queue, and it cuts against the current top-slot ordering:** JetBrains
  evaluated the already-listed **Qwen3.8-27B** and **chose the older Qwen3.6-27B instead**, because
  "Qwen3.8 needs reasoning enabled to work reliably, and with it on, tasks run roughly four times
  slower." The 2026-08-15 entry above gives Qwen3.8-27B the top slot on published benchmarks while
  noting its thinking-on-by-default `reasoning_effort` knob as a parameter to record; this is
  independent evidence that the knob is not free — reliability and 4× wall-clock are coupled to it, on
  Metal, in a real agent loop. On a project that already had to raise `timeout_minutes` 30 → 60 → 90
  for local runs, a 4× multiplier is a design constraint, not a footnote. It also raises the value of
  running the untested **Qwen3.6-27B** entry first, as the control the 3.8 comparison needs anyway.
  **Two further reusable findings, both §3 levers:** (1) **MTP + n-gram speculative decoding on a 27B
  under MLX "roughly doubles generation speed"** — §3 calls speculative decoding the top speed lever
  and records it as blocked on not having a draft model; n-gram drafting needs no draft model at all,
  so this is a cheaper first probe than any of the small-model pairings this list has been collecting.
  (2) An **int8-prefill patch** (`JetBrains/mlx-vlm`, branch `feature/int8-prefill/research`) plus
  ~40% more prefill throughput on M5 vs M4 — a serving lever retort does not currently have; note
  exp-24 found our runs generation-bound rather than prefill-bound, so expect little from this one.
  Their internal agent score was **29.5 ±2.5, level with Sonnet 4.5 (29)** and below GPT-5 (33), with
  reasoning off against cloud comparators with it on — treat as vendor-reported, like every other
  number here.
  Source: https://blog.jetbrains.com/junie/2026/08/junie-local-launch/
  — optimization write-up: https://blog.jetbrains.com/junie/2026/08/qwen-for-junie/
  — specs: https://junie.jetbrains.com/local
  — via: https://thenewstack.io/jetbrains-junie-local-agent/ (The New Stack, 2026-08-24)

- 2026-08-28 — **Qwen3.8-Flash-Next (Alibaba)** — *a genuinely last-cycle drop (weights **2026-08-26**)
  and the first entry admitted on the **borderline** size rule rather than comfortably under it: on
  parameter count it belongs with the excluded models below, and only a purpose-built 64GB quant keeps
  it in scope.* **`qwen-community-1.0` licence — NOT Apache 2.0**, unlike almost everything else here;
  read it before use rather than assuming permissive terms. It is the **first open-weight preview of
  the Qwen4 architecture**: a **125B multimodal MoE with 6B active** (512 experts, 11 active per token;
  three of every four layers Gated DeltaNet, the fourth Qwen Sparse Attention), plus a separate **51B
  N-gram embedding table** and a **4B MTP module** — ~180B of BF16 weights in total. **262,144 native
  context, 1M via YaRN** — the same window as our 35B/80B runs. Thinking is on by default with a
  reasoning-effort knob.
  **Size is the whole question, and the answer is "borderline, on a build designed for exactly this
  box".** A straight 4-bit of the 125B backbone alone is ~63 GB, which is the Ling-3.0-flash verdict
  (excluded, "~62 GB at 4-bit leaves no room for context or KV cache"). What changes the call is that
  the N-gram table lives in **its own shard and is memory-mappable** (the llama.cpp implementation
  follows Gemma-3N's per-layer-embedding offload), so AtomicChat ships an **`AD-3.84bpw-IQ4_XS-M64`
  build — 84.9 GB on disk, ~45.8 GB resident** with the table paged from SSD, reported at **36 tok/s
  on a 64 GB M4/M5 Max**.
  **Do not schedule a cell on that number — exp-62 ([past-experiments](past-experiments.md)) is direct evidence against it on THIS
  machine.** The 42 GB m80 at 262144 already sits *on* this box's memory ceiling: oMLX aborted a
  request at `usage 51.9 GB, ceiling 54.0 GB` and the server died, producing a 22.5 s all-zero cell.
  A ~45.8 GB resident model plus KV cache is very likely *over* that ceiling, and this box is an **M5
  Pro, not a Max**, so neither the bandwidth nor the throughput claim transfers. Budget a memory probe
  (and `iogpu.wired_limit_mb`) before anything else; a false zero from a dead server is exactly the
  failure mode CLAUDE.md's "suspect the harness before the model" rule exists for.
  **Serving: llamacpp only, and freshly so.** `serving.backend: llamacpp` is viable — the arch landed
  in **mainline llama.cpp via PR #27742, merged 2026-08-27** (Gated DeltaNet + Qwen Sparse Attention +
  the PLE/n-gram table), so pin a build at or after that merge. **No `mlx-community` build is
  confirmed**, and given the Muse Glimmer / Qwen3.8-27B precedent a VLM-converted MLX quant would need
  a tool-call smoke test anyway; oMLX is not a path here today. vLLM/SGLang have day-0 support but are
  not options on Metal.
  **Why it earns a slot despite all that:** its coding numbers are **DeepSWE 1.1 58.7 / SWE-bench Pro
  62.5**, with agentic **CoWorkBench 73.9** and **Toolathlon Verified 73.5**. Set against the
  already-listed **Qwen3.8-27B** (SWE-bench Pro 61.7, Terminal-Bench 73.0, ~17–19 GB, first-party MLX
  4-bit), that is **essentially the same coding score at roughly three times the resident footprint and
  a worse licence** — which is itself the finding worth recording, and the reason this ranks **below**
  the 27B rather than above it. Its real interest is as an *architecture* probe: it is the only
  candidate here that is a next-generation architecture rather than a post-training or size variation,
  and the ultra-sparse 6B-active + offloadable-memory design is the same "RAM stops constraining model
  size" bet as the Swiftlet backend section below — so a working cell would be evidence for both.
  Judge priority: **run Qwen3.8-27B first**; treat this as a memory-and-serving probe, not a scheduled
  grid cell.
  Source: https://www.marktechpost.com/2026/08/26/alibabas-qwen-team-releases-qwen3-8-flash-next-a-125b-multimodal-moe-with-6b-active-parameters-previewing-the-qwen4-architecture/
  — weights: https://huggingface.co/Qwen/Qwen3.8-Flash-Next
  — GGUF (64GB-targeted builds): https://huggingface.co/AtomicChat/Qwen3.8-Flash-Next-GGUF
  — local-run/memory notes: https://atomic.chat/blog/guides/how-to-run-qwen-3-8-flash-next-locally
  — llama.cpp arch support (merged 2026-08-27): https://github.com/ggml-org/llama.cpp/pull/27742

  **Addendum 2026-09-03 (user-supplied): the "125B in 6GB of VRAM" article — the n-gram table IS
  separable, and the headline is a FIT result with no throughput number behind it.** Gavin Li (the
  author of AirLLM) ran the **full bf16 `Qwen/Qwen3.8-Flash-Next` checkpoint (~360 GB on disk) at a
  measured 5.95 GB peak VRAM** on one **RTX 4090 (24 GB)**, via AirLLM 3.3.0 layer-wise streaming:
  the 48 hybrid layers are a few GB each in bf16, so they are loaded from disk one at a time,
  computed, freed. The 51B n-gram embedding — **~102 GB in bf16**, which HF concatenates into one
  decoder layer at load time — is **peeled out of its parent layer and `mmap`'d on the host, rows
  gathered on CPU**, so it is never resident in VRAM *or* materialized as anonymous RAM. Resident on
  the GPU is only the vision tower + the current decoder layer + activations. Stated requirement: an
  SSD and a **64 GB machine** (plus "hundreds of GB free on first run" for the per-layer split;
  `delete_original=True` reclaims the originals).
  **What this settles for us:** it is a second, independent confirmation of the load-bearing
  assumption in the entry above — that the 51B table is separable and pageable, which is what makes
  AtomicChat's "~45.8 GB resident" build possible at all. The table is not an obstacle.
  **What it does NOT do is justify a cell, and the headline is a trap of exactly the kind CLAUDE.md
  exists for.** Three reasons, in order of severity. (1) **The article reports no throughput number
  at all.** Its section headed "The numbers that matter" is *entirely* peak VRAM (the one chart is
  captioned "Peak VRAM"), and the reproduction snippet is `max_new_tokens=8` answering "Paris." (2)
  **Layer streaming is pathological for our workload.** It re-reads the decoder (~258 GB of the 360 GB,
  the table excepted) from SSD on **every forward pass, i.e. per token** — order ~50 s/token at
  ~5 GB/s NVMe. exp-24 ([past-experiments](past-experiments.md)) established our runs are **generation-bound, not prefill-bound**,
  which is the precise regime where this is worst; a retort task generating tens of thousands of
  tokens across many turns against a 90-minute timeout would not finish a single cell. A footprint
  result and a throughput result are not interchangeable, and only one of them is on offer here.
  (3) **It is CUDA, not Metal** — AirLLM + `.cuda()`, on a 4090. Nothing about it transfers to oMLX
  or to `serving.backend: llamacpp` on this box as written.
  Note also the provenance: this is the **tool author demonstrating his own tool**, not an
  independent benchmark, and its Opus 4.6 Max comparison table is Qwen's own reported numbers
  (SWE-bench Pro 62.5 vs 53.4, LiveCodeBench v6 91.9, SWE-bench Multilingual 81.0, CoWorkBench 73.9).
  **Verdict unchanged: run Qwen3.8-27B first.** This stays a memory-and-serving probe, and the only
  thing the article changes is that the *fit* half of that probe now has a second datapoint.
  Source: https://aiadvances.org/you-can-run-the-new-default-open-weights-model-qwen3-8-flash-next-125b-all-in-6gb-of-vram-2cab192882d3
  — AirLLM (MIT): https://github.com/lyogavin/airllm

- 2026-08-31 — **Tiel-Coder-35B-A3B (`peculiar-ragdoll`) — NOT a new model; community requants of the
  already-listed Ornith-1.5-35B-A3B, carrying three findings that change how that entry should be run.**
  It is `ornith-ai/Ornith-1.5-35B-A3B` (the 2026-08-22 top-slot entry) re-quantized with a different
  chat template — MIT, inherited; `Qwen35MoE`, 256 experts / 8 per token, 262K context; **21.1 GB MLX
  4-bit (`oQ4e`) / 22.4 GB GGUF `UD-Q4_K_XL`**, i.e. the same fit verdict as the parent entry. No new
  weights were trained, so it is not a candidate in its own right. **Why it is worth recording anyway
  — each item bears on a scheduled decision:**
  **(1) Ornith-1.5's MTP head was broken at launch and was FIXED UPSTREAM on 2026-08-23** — after the
  2026-08-22 entry was written. The repo documents the replacement (a trained head, kurtosis 25.1 with
  a 98-sigma outlier, versus the random init that shipped) and measures it on `UD-Q4_K_XL`:
  **1.22× (94.4 tok/s) at one drafted token, 1.11× (86.0 tok/s) at three, and 0.60× — a *loss* — at
  eight**, via llama.cpp `--spec-type draft-mtp` with `--spec-draft-n-max` / `--spec-draft-p-min`.
  **This is the §3 speculative-decoding lever with no draft model required**, on a model already
  queued, and it is the second such no-draft-model path after the JetBrains n-gram finding above — but
  note the speedup is modest and *inverts* past a small draft depth, so the sweep is the experiment,
  not the 1.22×. Verify the fix landed in whatever checkpoint we pull; a stale mirror still has the
  random head.
  **(2) A chat-template swap moved the scores materially, and the author attributes the delta to the
  template rather than the quantization.** The "Sharp" template baked into these checkpoints yields
  **SWE-bench-Live 12/25 — four more than Ornith-1.5 itself, and level with Opus 4.6 (medium)** —
  plus MMLU-Pro 73.7 and Claw-Eval multi-turn 67.2. Per CLAUDE.md the chat template is therefore a
  tuning parameter to **record**, not inherit: two checkpoints of identical weights are not
  interchangeable cells. (These are the requanter's own numbers on 25 problems — a reason to control
  for the template, not a result.)
  **(3) A measured cross-backend gap on identical weights: 0.7 MMLU-Pro points and ~24% difference in
  token count between the MLX and GGUF builds.** retort scores tokens as a first-class response and
  runs both `omlx` and `llamacpp`, so this is direct evidence that a backend switch mid-grid confounds
  the token and cost columns — pin one backend per comparison.
  **Caveat before touching either build: neither model card documents tool-calling at all** — and the
  parent entry's whole practical appeal is its native `qwen3_xml` / `qwen3_coder` parser. The MLX build
  is an `oQ4e` requant, the same *class* of third-party MLX conversion that produced the Muse Glimmer
  false zero (there it was a pre-embed-norm-fix oMLX build emitting no function calls at all); nothing
  says this one is broken, but a real `<tool_call>` smoke test on the specific checkpoint is mandatory
  before any grid, and **prefer the first-party `ornith-ai` MLX 4-bit / GGUF** already linked in the
  2026-08-22 entry unless the MTP head is what is being tested.
  Source (GGUF): https://huggingface.co/peculiar-ragdoll/Tiel-Coder-35B-A3B-GGUF
  — MTP build + speculative-decoding numbers: https://huggingface.co/peculiar-ragdoll/Tiel-Coder-35B-A3B-GGUF-MTP
  — MLX 4-bit: https://huggingface.co/peculiar-ragdoll/Tiel-Coder-35B-A3B-MLX-oQ4e
  — parent entry's weights: https://huggingface.co/ornith-ai/Ornith-1.5-35B-A3B

- 2026-09-04 — **K2 Horizon 32B and K2 Horizon MoVA 36B-A4B (IFM / MBZUAI)** — *a genuinely
  last-cycle drop (published **2026-09-03**, yesterday), the first **MBZUAI/IFM-lineage** candidate,
  and the only entry on this list that is **fully open — weights, training code, data mixtures,
  intermediate checkpoints and evaluation logs**, not just open weights.* **Apache 2.0** (weights and
  code; dataset licensing follows the underlying data). Six models shipped at once — 0.9B, 3.7B, 7B,
  **32B dense**, **36B-A4B MoE**, 375B-A23B — of which **two are in scope here**: the **32B dense**
  (~69.6 GB BF16 → **~16 GB at 4-bit**) and the **MoVA 36B-A4B**, a sparse MoE with IFM's new
  **Mixture-of-Value Attention**, 36B total / ~4B active (~74.9 GB BF16 → **~18 GB at 4-bit**). Both
  fit 64GB with enormous headroom. **524,288 native context** — twice the 262K our 35B/80B runs use,
  and the largest native window of any candidate here. Pretrained on ~20T tokens (roughly half
  synthetic), then post-trained on 100M+ generated tasks. **Tool-calling is native and unusually
  flexible: the chat template emits JSON, XML *or* XML-typed tool calls, selected via
  `chat_template_kwargs`** — so the shape our Hermes parser wants can be chosen rather than worked
  around, which is the single strongest practical argument for a cell.
  **Serving is the blocker, and it is a Laguna-class arch gate — probe before scheduling anything.**
  The `k2-horizon` architecture is **not in mainline llama.cpp**: IFM's own GGUF cards say a PR is "in
  progress" and direct users to the **MBZUAI-IFM llama.cpp fork** in the meantime, which is exactly the
  unmerged-upstream blocker that stopped Laguna XS 2.1. **No `mlx-community` build exists**, and the
  MoVA attention is a new mechanism, so oMLX is not a path today either. Worse for a quick probe:
  **IFM's GGUF repos ship BF16 tensors only** (69.6 / 74.9 GB), so even on the fork a cell needs a
  4-bit quant produced locally. `serving.backend: llamacpp` is the realistic path once the PR merges;
  until then this is a re-check entry, not a schedulable one.
  **Three tuning parameters to record per CLAUDE.md, and the first two are traps this project has
  already paid for.** (1) Recommended sampling is **temperature 1.0 / top_p 0.95** — precisely the
  unrecorded default that cost this project half its local reliability; set and verify it deliberately.
  (2) Reasoning is separated into a `reasoning_content` field and the card says to **always** set
  `reasoning_effort="high"` — record the mode, as for KAT-Coder / Qwen3.8-27B / Ornith-1.5, and note
  the JetBrains Junie finding above that reasoning-on cost ~4× wall-clock on a 27B under MLX. (3) These
  are **"Stage 1" checkpoints with a final checkpoint still to come** — pin the revision hash, and
  expect to re-run if the final lands.
  **On the benchmarks, be precise about what is and is not known: the published coding numbers are for
  the 375B flagship, not for either in-scope variant.** The 375B-A23B reports **Terminal-Bench 2.1
  70.2 and SWE-bench Pro 42.6** (AA-LCR 76.0, tau3-Banking 34.0); IFM claims state-of-the-art *per size
  class* and sets the 0.9B/3.7B/7B as SOTA at their scales, but publishes no isolated 32B or 36B-A4B
  coding score. So there is **no direct evidence yet that either in-scope variant beats our incumbent
  35B** — treat this as an unmeasured candidate, and note the flagship's own 70.2/42.6 already trails
  the already-listed Ornith-1.5 (Terminal-Bench 74.8) and Qwen3.8-27B (73.0) on the same benchmarks.
  **Why it earns a slot anyway:** the 512K context is a genuinely new point on the context axis, whose
  first-order effect this project has already measured twice (exp-16's 0.08 → 0.33 at 128K, exp-38's
  TypeScript unlock at full context); MoVA is a new attention mechanism rather than another Qwen
  derivative or post-training variation; and the fully-open training data makes it the one candidate
  where a surprising result could actually be traced. Judge priority **below the zero-friction entries
  (Ornith-1.5, Granite 4.2, Qwen3.8-27B)** purely on the serving gate — re-check when the llama.cpp PR
  merges or an MLX build appears. *(The **375B-A23B** flagship is oversized — ~190 GB at 4-bit, same
  verdict as GLM-5.3-Flash; recorded so it is not re-investigated. The **7B and smaller** are too small
  to be subjects and carry a `k2-horizon` vocab, not Qwen's, so they are no more plausible as draft
  models for the 35B/80B than LFM2.5 — see that entry's vocab caveat.)*
  Source: https://ifm.ai/blog/k2
  — via: https://www.hpcwire.com/aiwire/2026/09/03/institute-of-foundation-models-releases-fully-open-k2-horizon-models-with-weights-code-and-training-data/
  — release summary: https://ai-tldr.dev/releases/ifm-k2-horizon/
  — 32B weights: https://huggingface.co/IFM/K2-Horizon-32B
  — 36B-A4B weights: https://huggingface.co/IFM/K2-Horizon-MoVA-36B-A4B
  — GGUF (BF16 only, needs the IFM llama.cpp fork): https://huggingface.co/IFM/K2-Horizon-32B-GGUF ·
  https://huggingface.co/IFM/K2-Horizon-MoVA-36B-A4B-GGUF

- 2026-09-23 — **MiMo-V2.6-Distill-Qwen-9B (Xiaomi)** — *a genuinely last-cycle drop (weights
  **2026-09-21**), the first **Xiaomi-lineage** candidate, and the best-evidenced small entry this
  list has: it beats every other sub-10B candidate here on agentic coding while leaving ~58 GB free.*
  **MIT licence**, **9B dense**, **SFT-distilled from `Qwen3.5-9B`** on 77.4B tokens of MiMo-V2.6
  output — code 29.9%, general agent 28.5%, visual 27.4%, cyber 14.2%. **~5–6 GB at 4-bit.** Reported
  **SWE-bench Verified 61.1 (avg@3), SWE-bench Pro 44.6, Terminal-Bench 2.1 37.1, AutomationBench
  v1.0.6 30.3** — against its own Qwen3.5-9B base at 5.0 AutomationBench, i.e. the distillation is
  doing nearly all the work. For scale on this list: 61.1 SWE-bench Verified is level with the
  already-listed **Granite 4.2 30B (57.0)** at a third the weights, and close behind
  **Ornith-1.5-9B (71.8)**, the current small-entry leader.
  **Serving is a straight load on both retort backends with no gate-probe and no convert** — the arch
  is plain Qwen3.5 dense, `ggml-org/MiMo-V2.6-Distill-Qwen-9B-GGUF` ships (i.e. a first-class
  llama.cpp build, not a community guess) alongside bartowski-class mirrors, and a
  `MiMo-V2.6-Distill-Qwen-9B-MLX` community build exists. Tool-use and agentic tags are on the card;
  thinking is controlled by `enable_thinking` with a dedicated **`mimo` reasoning parser**, and the
  chat template is **MiMo v2.6's own, not Qwen's** — *that* is the thing to smoke-test, because our
  Hermes loop drives on OpenAI-format `tool_calls` and a non-Qwen template is exactly where the
  `<tool_call>` shape drifts. Record the thinking mode as for KAT-Coder / Qwen3.8-27B.
  **Two reasons to want it, and they are the same two the Nanbeige entry has — but better founded.**
  (1) As a **draft model** for the §3 speculative-decoding lever: unlike LFM2.5 (Liquid vocab) and
  Mellum2 (trained from scratch), this is a **Qwen3.5-9B** derivative, so its tokenizer is Qwen-family
  and a pairing with the 35B/80B targets is *plausible* rather than hopeless — verify vocab identity
  before assuming it, exactly as for Ornith-1.5-9B. (2) As a subject, it is the far end of the size
  axis with real agentic-coding numbers behind it rather than inferred capability.
  **Two caveats, stated plainly.** (a) Xiaomi positions this as "a supervised fine-tuned checkpoint
  intended as a starting point for agentic RL research" — **not** as a shipped small coder, so treat
  the benchmark table as a research artifact. (b) Its 1.02T-A42B **Pro** and 309B-A15B **Flash**
  siblings are the headline models (Pro is first of 114 open-weight models on the Artificial Analysis
  index) and both are hopelessly oversized here — ~510 GB and ~155 GB at 4-bit — so the 9B is the only
  variant in scope. Judge priority **alongside Ornith-1.5-9B**, below every 27B–35B coder-specialised
  entry; the two 9Bs should be run together or neither, since they are the same question asked of two
  lineages.
  Source: https://www.eweek.com/news/xiaomi-mimo-v26-open-source-rl-reproduction/
  — via: https://thenextweb.com/news/xiaomi-mimo-v2-6-open-weight-model-anthropic-distillation
  — weights: https://huggingface.co/XiaomiMiMo/MiMo-V2.6-Distill-Qwen-9B
  — GGUF: https://huggingface.co/ggml-org/MiMo-V2.6-Distill-Qwen-9B-GGUF
  — MLX: https://huggingface.co/prithivMLmods/MiMo-V2.6-Distill-Qwen-9B-MLX

- 2026-09-28 — **Ternary Bonsai 2 27B (PrismML)** — *published **2026-09-17**; the successor to the
  2026-08-03 Bonsai 27B entry, and now a ternary compression of the already-listed **Qwen3.8-27B**
  rather than of Qwen3.6-27B.* Apache 2.0, **27.36B params (24.35B backbone, same arch as the base —
  ~75% linear-attention / 25% full-attention layers)**, 262K context, thinking mode and **tool
  calling retained**. **5.93 GB (`PTQ1_0`, ~1.7 bits/weight) or 7.25 GB (`PQ2_0`)** — leaves ~58 GB
  free. PrismML claims 98.2% of Qwen3.8-27B's 20-benchmark aggregate (83.9 vs 85.4), LiveCodeBench v6
  90.07 — **but the agentic numbers are where the loss lands: SWE-bench Verified 60.8 (~75% of full
  precision) and Terminal-Bench 2.1 retention also ~75%.** That makes it the cleanest quant-level
  probe this list has: paired with a stock 4-bit Qwen3.8-27B it measures whether ~1.7-bit weights
  survive a *multi-turn agent loop* — exactly the §3 finding that quantization error surfaces as
  tool-loop stalls that single-turn benchmarks cannot see. **Measure the stall rate first.**
  **Serving is the blocker: stock llama.cpp rejects `PTQ1_0`/`PQ2_0`** — a run needs PrismML's
  llama.cpp fork (or their MLX build, which ships; oMLX compatibility with the ternary format is
  unverified). Vendor decode figure on an **M5 Pro: 27.7 tok/s** with their kernels. Gate-probe the
  fork + a real `<tool_call>` before any grid, and inherit the Qwen3.8-27B temp-1.0 / thinking-mode
  recording caveats. Run only after the Qwen3.8-27B 4-bit baseline exists, or it has no control.
  Source: https://prismml.com/news/bonsai-2-27b
  — via: https://www.marktechpost.com/2026/09/18/prismml-releases-ternary-bonsai-2-27b-a-5-9-gb-apache-2-0-model-retaining-98-2-of-qwen3-8-27b-performance/
  — docs: https://docs.prismml.com/bonsai-2-27b

- 2026-09-30 — **ThinkingCap-Qwen3.8-27B (BottleCap AI)** — *published **2026-09-24**; a fine-tune of
  the already-listed **Qwen3.8-27B** with one narrow goal — shorter reasoning traces — which is
  exactly the cost the JetBrains Junie entry above flagged (3.8 "needs reasoning enabled to work
  reliably, and with it on, tasks run roughly four times slower").* 28B bf16, same arch, multimodal.
  Vendor-reported across 12 benchmarks: **37.2% fewer thinking tokens for a 0.86 pp accuracy cost** —
  but the saving is smallest where retort works: **Terminal-Bench 2.1 −0.56 pp for only a 10.7% cut**,
  τ²-bench −1.01 pp for 30.9%, LiveCodeBench v6 +0.07 pp for 20.3%. **First-party
  `bottlecapai/ThinkingCap-Qwen3.8-27B-MLX-4bit-DWQ` at 21 GB** (mixed 4/8-bit — DWQ is the scheme
  exp-68/69 found eliminates stalls on the 30B) plus first-party GGUF (16–55 GB) → fits 64GB with
  enormous headroom, no convert. Tool calls use the Qwen3 reasoning parser + `qwen3_xml`, our parser
  family. **Caveats:** (1) **licence is PolyForm Small Business 1.0.0 + a personal-use grant, and the
  weights are gated** — not Apache like its base; read it before use. (2) Recommended sampling is
  **temperature 1.0 / top_p 0.95 / top_k 20** with `xhigh` effort — the temp-1.0 trap; set, verify and
  record both. (3) Inherits Qwen3.8-27B's llama.cpp Gated-DeltaNet build requirement and the
  smoke-test-a-real-`<tool_call>` rule. **Why it earns a slot:** a matched-base probe where the only
  variable is thinking length, so tokens and wall-clock — first-class retort responses — are the
  response, not pass-proportion. Run only after the stock Qwen3.8-27B 4-bit baseline exists, or it has
  no control. (A `ThinkingCap-Qwen3.6-27B` sibling also ships.)
  Source: https://bottlecapai.com/post/thinkingcap-qwen3-8-27b/
  — via: https://www.marktechpost.com/2026/09/24/bottlecap-ai-releases-thinkingcap-qwen3-8-27b-37-2-fewer-thinking-tokens-at-a-0-86pp-accuracy-cost/
  — weights: https://huggingface.co/bottlecapai/ThinkingCap-Qwen3.8-27B
  — MLX 4-bit DWQ: https://huggingface.co/bottlecapai/ThinkingCap-Qwen3.8-27B-MLX-4bit-DWQ
  — GGUF: https://huggingface.co/bottlecapai/ThinkingCap-Qwen3.8-27B-GGUF

- 2026-10-01 — **Holo4-35B-A3B (H Company)** — *published **2026-09-28/29**; a borderline admit in the
  Agents-A1/Apodex class, but unlike both it is a **true matched-base probe on the exact
  `Qwen3.6-35B-A3B` in our hermes-lcm+35B stack**.* **Apache 2.0** (the sibling **Holo4-27B**, on a
  Qwen3.8-27B base, is **CC BY-NC 4.0** — non-commercial; the 35B is the one to use), 256K context,
  **~20–22 GB at 4-bit → fits 64GB with enormous headroom**. Post-trained as a *generalist
  computer-use* agent — GUI, written code, MCP and direct API calls — so it is tool-calling native,
  but **it reports no SWE-bench, Terminal-Bench or LiveCodeBench at all** (OSWorld 2.0, AndroidWorld,
  AutomationBench only). Weights ship in BF16 / FP8 / NVFP4 / **4-bit GGUF**, with MLX quants mentioned
  in its deployment notes (unconfirmed which repo) — the arch is our incumbent's, so oMLX/llamacpp
  should be a straight load with no arch gate-probe. **Why it earns a slot:** it asks the Agents-A1
  control question — what does heavy *non-coding* agentic post-training do to coding? — on a
  **matched** base rather than a sibling generation, so a regression or gain against our existing 35B
  numbers is attributable to post-training alone. **Caveats:** tool-call format/parser is not
  documented (it ships its own `hai-agents` harness) — smoke-test a real `<tool_call>` through Hermes
  before any cell; sampling and thinking mode undocumented, so set, verify and record them. Judge
  priority below every coder-specialised entry, alongside Agents-A1 and Apodex.
  Source: https://huggingface.co/blog/Hcompany/holo4
  — via: https://www.marktechpost.com/2026/09/29/h-company-releases-holo4-open-weight-computer-use-models-that-click-code-and-call-tools-across-desktop-web-android-and-apis/
  — weights: https://huggingface.co/Hcompany/Holo4-35B-A3B

- 2026-10-05 — **Qwen3.8-Flash-Next-GSQ-RCO-Coder (ISTA-DASLab) — NOT a new model; a coder-targeted
  expert-pruned + 3.5-bpw quant of the already-listed Qwen3.8-Flash-Next, and it changes that entry's
  memory verdict.** Half the routed experts (256 of 512 per layer) are **removed** rather than
  quantized, the rest stored at 3.5 bpw: **29.6 GB resident shard + a 28.8 GB n-gram lookup shard that
  can be disk-served** (58.4 GB on disk vs 354 GB BF16). The 2026-08-28 entry's blocker was AtomicChat's
  ~45.8 GB resident build sitting over exp-62's 54 GB ceiling; **~30 GB resident leaves real room for
  KV cache on this box.** Vendor-reported retention vs the full model: **LiveCodeBench v6 86.28 vs
  87.43 (98.7%), SWE-bench Verified 75.60 vs 82.80 (91.3%)** — i.e. above Qwen3.8-27B-class coding
  numbers at roughly twice its resident footprint. Card says **stock llama.cpp** (pin a build after
  PR #27742). **Caveats:** (1) **tool-calling is not documented at all** — expert pruning is exactly
  where a tool-call format can silently break; smoke-test a real `<tool_call>` through Hermes first.
  (2) The card says **Apache 2.0, inherited** — but the Flash-Next entry above records the base as
  `qwen-community-1.0`; read the base licence before use. (3) Pruning + 3.5 bpw is a quant-scheme
  change; per §3, **measure the stall rate first**. Still ranks below Qwen3.8-27B (run that first), but
  this is now the realistic way to run a Flash-Next cell here.
  Source: https://huggingface.co/ISTA-DASLab/Qwen3.8-Flash-Next-GSQ-RCO-Coder-GGUF

- 2026-10-05 — **Xing4.0-29B-A4B (China Telecom AI / XingChen-AGI)** — *surfaced via Hugging Face
  trending (GGUF updated ~2026-09-28); the training report is arXiv 2512.24157 (Dec 2025), so treat it
  as a gap entry rather than a last-cycle drop until the weights' publish date is confirmed.* **Apache
  2.0, 29B total / 4B active MoE** (64 routed experts, 4 active; **MLA + mHC + MTP** architecture —
  not a Qwen derivative, first China-Telecom-lineage candidate), **256K context, extensible to 512K**.
  Explicitly targets agent frameworks **including Hermes**, plus OpenCode / Claude Code. Vendor-reported
  **SWE-bench Verified 75.0, Terminal-Bench 2.1 57.5**, Claw-Eval 76.55. **Q4_K_M 19 GB → fits 64GB with
  enormous headroom**; community GGUF ships (IQ2_M 9.9 GB → F16 62.5 GB) with llama.cpp instructions,
  **no MLX build**. **Caveats:** (1) MLA + mHC is an unusual arch — confirm **mainline** llama.cpp
  loads it (not a fork) before scheduling, a Laguna-class gate; (2) tool-call parser not documented —
  smoke-test a real `<tool_call>`; (3) recommended sampling **temp 0.8 / top_p 0.95 /
  repetition_penalty 1.05** for coding — repetition_penalty derailed our tool loop before (CLAUDE.md),
  so set, verify and record it, and record the `enable_thinking` mode. Its built-in **MTP head** also
  makes it a no-draft-model probe for §3's speculative-decoding lever.
  Source: https://huggingface.co/XingChen-AGI/Xing4.0-29B-A4B
  — GGUF: https://huggingface.co/Venastine-Research/Xing4.0-29B-A4B-GGUF

- 2026-10-10 — **Mellum2.1-12B-A2.5B-Thinking (JetBrains)** — *published **2026-10-08**; the successor
  to the already-listed **Mellum2** (2026-08-14 borderline entry), same architecture, with the gain
  coming almost entirely from RL in real software environments.* **Apache 2.0**, **12B total / 2.5B
  active MoE** (64 experts, 8 active), **131,072 context**. **GGUF builds from ~7.0 GB** (llama.cpp /
  Ollama / LM Studio) → leaves essentially the whole 64GB free; no MLX build confirmed. Vendor-reported
  **SWE-bench Verified 47.0 vs 2.0 for Mellum2 Thinking** under the same Pi harness, LiveCodeBench v6
  82.0, but **Terminal-Bench 2.1 17.4** — below Qwen3.5-9B's 21.7. Serving guidance is vLLM with the
  `qwen3` reasoning parser and **optional Hermes tool calling** (our parser family); "GGUF/MTP heads
  coming soon" per the card. **Why it moves from borderline toward admissible:** Mellum2 was marked
  down for having no agentic-coding numbers worth the name; 2.1 is a matched-architecture probe where
  **RL-on-repos is the only variable**, and 47.0 SWE-bench Verified puts it near MiMo-V2.6-Distill-9B
  (61.1) / Ornith-1.5-9B (71.8) in the small-model slot. **Caveats:** (1) verify mainline llama.cpp
  loads the GGUF and that a real `<tool_call>` survives through Hermes; (2) record the thinking mode
  and sampling (set/verify per CLAUDE.md); (3) as a §3 **draft model** it still needs a vocab-identity
  check against the Qwen targets — trained from scratch, so likely its own vocab. Judge priority:
  alongside the two 9Bs, below every 27B–35B coder.
  Source: https://www.marktechpost.com/2026/10/08/jetbrains-releases-mellum2-1-a-12b-moe-open-model-for-coding-agents/
  — tracker: https://www.llmreference.com/model/mellum2-1-12b-thinking

- 2026-10-15 — **LFM2.5-24B-A2B (Liquid AI)** — *published **2026-10-13**; a borderline admit in the
  LFM2.5-2.6B / Agents-A1 class: agentic and tool-calling native, explicitly benchmarked against our
  incumbent Qwen3.6-35B-A3B, but not coding-specialised.* **24.0B total / 2.45B active MoE** (64
  experts, top-4; 40 layers = 30 double-gated short-conv + 10 GQA — Liquid's hybrid-conv arch),
  **131,072 context**, 128K vocab, reasoning-only (always emits a chain of thought), 36T training
  tokens. **~13–14 GB at 4-bit → fits 64GB with enormous headroom.** **Serving is first-party on both
  backends** — Liquid ships GGUF and **MLX-4bit** checkpoints with day-one llama.cpp/MLX support
  (vendor: 184 tok/s on M5 Max at Q4_K_M), so no arch gate-probe beyond confirming oMLX loads the
  LFM2 MoE. **Evidence vs our incumbent (vendor-reported):** matches Qwen3.6-35B-A3B on BFCL v4 (65.01
  vs 65.00), ToolSandbox 80.71, leads or ties on 5 of 8 tool/agentic benchmarks — but **Qwen3.6-35B
  leads on SWE-bench Verified (OpenCode harness)**, the one coding number reported. **Caveats:** (1)
  tool calls are **Pythonic syntax between special tokens**, not `<tool_call>` JSON/XML — the likeliest
  silent false zero through Hermes; smoke-test a real call first. (2) Recommended sampling is temp 0.1
  / top_k 50 / **repetition_penalty 1.05** — repetition_penalty derailed our tool loop before
  (CLAUDE.md); set, verify and record. (3) Licence is presumably Liquid's own `lfm1.0` (as for
  LFM2.5-2.6B) — confirm on the card. **Why list it:** the first LFM model large enough to be a real
  subject, with a ~1/14 active-param ratio and a direct head-to-head against the 35B already in
  `master.db`; judge priority below every coder-specialised entry. Not a draft-model candidate
  (Liquid vocab, see LFM2.5-2.6B).
  Source: https://www.liquid.ai/blog/lfm2-5-24b-a2b
  — via: https://www.unite.ai/liquid-ai-releases-open-weight-lfm2-5-24b-a2b-for-on-device-agents/
  — weights: https://huggingface.co/LiquidAI/LFM2.5-24B-A2B

- 2026-10-16 — **NVIDIA Nemotron 3.5 Bolt / `NVIDIA-Nemotron-3.5-Bolt-74B-A9B-24GB`** — *published
  **2026-10-15**, same-day via The New Stack; the first entry on this list that is **natively 2-bit**
  rather than a community requant, and the largest-parameter model that plausibly fits here.*
  **OpenMDW-1.1**, **74B total / 9B active Mamba-2–Transformer hybrid "LatentMoE"** (plus a C-RADIO v4-H
  vision encoder — dead weight for retort's text tasks), compressed via NVIDIA's Star Elastic from
  Nemotron 3.5 Super VL 120B-A12B, **256K context**. **~24 GB packed** — routed/shared experts at
  IQ2-XXS (~2.06 bpw) with quantization-aware training, Mamba layers NVFP4, embeddings Q8_0 → fits 64GB
  with ~40 GB to spare. Tool calling native with the **`qwen3_coder` parser** (our parser family);
  `enable_thinking` toggle plus a `medium_effort` mode, `ultra_v3` reasoning parser. Vendor-reported
  **Terminal-Bench 2.1 50.98**, PinchBench 87.82, MCP-Atlas 52.20 — **no SWE-bench reported** (card
  says SWE-style RL was used). For scale: the already-listed Nemotron 3.5 Lightning 30B-A3B reports
  Terminal-Bench 24.58, so Bolt roughly doubles it at ~the same resident footprint.
  **Serving is the gate, and it is real.** The card documents **vLLM (nightly + `b12x`) and SGLang on
  NVIDIA Ampere/Hopper/Blackwell only**; a GGUF build is listed but **llama.cpp, MLX and Apple Silicon
  are not mentioned**, and the **NVFP4 Mamba layers** are a CUDA format — confirm mainline llama.cpp
  loads the mixed IQ2_XXS/NVFP4/Q8_0 GGUF on Metal before anything else; no `mlx-community` build exists.
  *Side note on the hybrid-arch gate:* unsloth now ships a llama.cpp **UD-Q4_K_XL GGUF of Nemotron 3.5
  Lightning 30B-A3B (~20 GB) with Metal instructions**, which suggests the `nemotron-h` loading blocker
  recorded in the 2026-08-11 Lightning entry has been fixed upstream — one probe of that GGUF may unblock
  Lightning, Nemotron-Cascade-2 and this entry's arch together. **Caveats per CLAUDE.md:** (1) sampling
  is **temperature 1.0 / top_p 0.95** — the temp-1.0 trap; set, verify, record; (2) record thinking mode;
  (3) a 2-bit model is exactly where §3 found quantization error surfaces as **tool-loop stalls** — measure
  the stall rate first, and smoke-test a real `<tool_call>` through Hermes. **Why it earns a slot:** a
  74B-class agent model at a 9B-active / 24 GB footprint is a new point on the size-vs-memory frontier
  (cf. the 80B incumbent at ~42 GB), and its QAT 2-bit is the vendor-native answer to the quant-level
  question Bonsai/OrcaSAQ ask with post-hoc requants. A 4 GB sibling, **Bolt E4B**, is due 2026-10-23.
  Source: https://research.nvidia.com/labs/nemotron/Nemotron-3.5-Bolt-24GB/
  — via: https://thenewstack.io/nvidia-nemotron-bolt-laptop/ (The New Stack, 2026-10-15)
  — announcement: https://blogs.nvidia.com/blog/nemotron-3-5-super-vl/
  — weights: https://huggingface.co/nvidia/NVIDIA-Nemotron-3.5-Bolt-74B-A9B-24GB
  — Lightning GGUF (arch-gate probe): https://huggingface.co/unsloth/NVIDIA-Nemotron-3.5-Lightning-30B-A3B-GGUF

- 2026-11-06 — **Flint (Recursive) — `RecursiveSI/flint`** — *published **~2026-10-19/21**; coder-specialised,
  and the first candidate built by an "autoresearch" system (Recursive's Eureka Machine).* **Apache 2.0**,
  **39.8B total / ~2.5B active MoE** (49 layers, 256 routed experts, 6 active + 1 shared), **262,144
  context** — same window as our 35B/80B runs. Pitched at investigating codebases, fixing bugs,
  implementing features and writing tests. Vendor-reported **SWE-bench Verified 74.2, Terminal-Bench 2.1
  54.9** (SWE-bench Pro v2 89.7 — a different benchmark version, not comparable to the Pro numbers above).
  BF16 ~80 GB → **~22–26 GB at 4-bit, fits 64GB with plenty of headroom**. OpenAI-compatible tool calls;
  reasoning returned in `reasoning_content`. **Serving is the gate:** upstream documents SGLang only;
  community MLX 4-bit builds exist (`mlx-community/flint-OptiQ-4bit` 25.6 GB — but **stock mlx-lm has no
  `flint` class** and needs the `mlx-optiq` package; `nativ-community/flint-4bit` via mlx-vlm ≥ 0.7.10) and
  only an IQ3_M community GGUF — so confirm oMLX loads it before scheduling, and treat a VLM-converted quant
  with the Muse Glimmer suspicion (smoke-test a real `<tool_call>` through Hermes). **Caveats per CLAUDE.md:**
  sampling is **temperature 1.0 / top_p 0.95 / top_k 20** — the temp-1.0 trap; Recursive warns of "inappropriate
  tool calls" and community quanters report it is quant-sensitive, so **measure the stall rate first**.
  Free on OpenRouter (`recursive/flint-v1.0:free`), and OpenHands is a launch partner. Judge priority:
  alongside Xing4.0 among the new-lineage coders, below the zero-friction Ornith-1.5 / Qwen3.8-27B.
  Source: https://huggingface.co/RecursiveSI/flint
  — via: https://www.nocode.mba/ai-release-tracker/releases/recursive-flint
  — OpenHands: https://www.openhands.dev/blog/recursive-flint-on-openhands
  — MLX 4-bit: https://huggingface.co/mlx-community/flint-OptiQ-4bit

- 2026-11-06 — **Clover-35B-A3B-Preview (DiffuSpace) — BLOCKED on serving, re-check** — *published
  **~2026-10-29/30**; the first **diffusion** LLM on this list, and a matched-base probe on our incumbent.*
  **Apache 2.0**, **35B total / ~3B active MoE built on the `Qwen3.6-35B-A3B` backbone** (40 layers, full
  attention + Gated DeltaNet) with **block diffusion** decoding instead of autoregression, thinking mode,
  **128K context** (half our 35B's 262K). Vendor claims it beats autoregressive Qwen3.6-35B-A3B on agentic
  coding and tool use; independent hands-on testing (MindStudio) found gaps in coding. ~69 GB BF16 → would be
  ~20 GB at 4-bit, but **no low-bit quant exists, and neither oMLX nor mainline llama.cpp serves a diffusion
  decoder** — not runnable here today. **Why list it:** same base, same size as the 35B in `master.db`, with
  **the decoding paradigm** as the variable — a direct test of whether parallel diffusion decoding helps a
  generation-bound agent loop (exp-24). Re-check when an MLX/llama.cpp path or 4-bit build appears.
  Sources: https://huggingface.co/Diffuspace/Clover-35B-A3B-Preview
  — https://af.net/realtime/diffuspace-releases-clover-35b-a3b-open-source-diffusion-language-model-built-on-qwen-backbone/
  — https://www.mindstudio.ai/blog/tag/diffusion-language-model

- 2026-11-09 — **Ripple-65B Preview (Ricursive Intelligence) — `ricursiveAI/Ripple-65B-Preview` — a
  BORDERLINE admit on size** — *published **2026-11-04**; first Ricursive-lineage candidate and the
  largest *dense* model this list has admitted.* **Apache 2.0**, **65B dense Transformer** (80 layers,
  d_model 5120; Gemma-3N-like design with SWA + global NoPE layers and gated attention), pretrained from
  scratch on 12T tokens, **up to 1M context** (SFT/RL at 128K). Vendor-reported **Terminal-Bench 2.1 80.5
  (OpenCode harness; lower under Terminus 2), SWE-bench Verified 76.5, SWE-bench Pro v1.0 61.42, MCP
  Atlas 71.67, DeepSWE 1.1 44.3** — the highest Terminal-Bench number on this list, though DeepSWE is far
  below Opus 5.5's 74.2. **Size is the question:** BF16 is ~130 GB, so a 4-bit build is **~36–38 GB
  resident** — under the ~48 GB bar, but it is *dense*, so every token reads all 65B weights: expect
  single-digit tok/s generation on this M5 Pro (HN commenters say the same of unified-memory machines),
  and exp-24 showed our runs are generation-bound — budget the timeout accordingly, and check KV headroom
  against exp-62's 54 GB ceiling before raising context. **Serving is unverified:** upstream documents
  NVIDIA only (BF16, an experimental **NVFP4** 57 GB checkpoint — CUDA format, not usable here); HF lists
  43 community quants including a Q4 GGUF but no confirmed `mlx-community` build, and the novel arch must
  be gate-probed on mainline llama.cpp / oMLX. **Tool-call format and parser are not documented** — smoke-test
  a real `<tool_call>` through Hermes; sampling is undocumented, so set, verify and record it. A **DFlash2
  speculative-decoding draft model** ships alongside — a matched draft for §3's speed lever, which is
  exactly what a slow dense model needs. **Why list it:** a from-scratch, non-Qwen dense coder with
  frontier-class Terminal-Bench claims, and the far dense end of the §3 MoE-vs-dense question. Judge
  priority below the zero-friction MoEs (Ornith-1.5, Qwen3.8-27B) because of its speed and serving risk.
  *(Also this cycle: no new Track B model or version — `gpt-6.2-astra` and Fable/Mythos 5.5 remain leaks/rumours
  with no announcement, id or price; The New Stack AI category still returns HTTP 403.)*
  Source: https://huggingface.co/ricursiveAI/Ripple-65B-Preview
  — blog: https://www.ricursive.com/ripple
  — via: https://thursdai.news/releases/2026-11 ·
  https://www.developersdigest.tech/blog/ripple-65b-open-weight-agentic-coding-dense-local-2026

- 2026-11-10 — **Claude Fable 5.2 (Anthropic) — `claude-fable-5-2`** — *released **2026-11-09**; the point
  release after the Fable 5.1 that exp-65/exp-70 measure, and CHEAPER than it.* Facts from Anthropic's own
  model page, not a news story: **$8 in / $40 out per 1M** (down 20% from 5.1's $10/$50), **cache read $0.20**
  (2.5% of input), cache writes $10 (5m) / $16 (1h); batch 50% off. **1M context**, 128K max output,
  knowledge cutoff Jun 2026. **Adaptive thinking, always on; effort low / medium / high / xhigh / max —
  API default `high`, but the announcement says Claude Code defaults to `medium`** — a default that
  differs by surface, so set it explicitly and record it per CLAUDE.md (exp-65 settled `low` for 5.1).
  Forced tool use returns 400; non-default `temperature`/`top_p`/`top_k` return 400. **Fast mode**
  (up to 2.5× faster generation) at **$16 / $80** — a cloud §3 speed lever; available in Claude Code.
  Reachable as `claude --model claude-fable-5-2` (Bedrock `anthropic.claude-fable-5-2`); check the
  installed CLI (2.1.319) knows the id and prices it at list on a smoke cell — the CLI reports its own
  `total_cost_usd`, so `src/retort/pricing.py` (OpenAI-only) needs no entry, but the Sonnet/Haiku 5.5
  `costBasis: unknown` trap means verify the cost matches list. Vendor-reported: FrontierSWE v2 **69.9**
  (5.1: 56.3, Opus 5.5: 62.3, Astra: 65.5), FrontierCode 2.0 49.1 at xhigh. **Framing:** exp-70 (Fable 5.1
  13×2 grid, ~$65–110) is still unrun — **consider running it on 5.2 instead**, since 5.2 supersedes 5.1
  at a lower price; routine and brazil are saturated for frontier models, so it measures cost and clock,
  and 5.1 → 5.2 on matched cells answers the §2 "is the point release more expensive" question again.
  Sources: [Anthropic model page](https://platform.claude.com/docs/en/models/fable-5-2/overview),
  [Anthropic announcement](https://www.anthropic.com/claude-fable-and-mythos-5-2),
  [CNBC](https://www.cnbc.com/2026/11/09/anthropic-claude-fable-5-2-mythos-5-2.html).
  *(**Claude Mythos 5.2**, same day, same price/specs — restricted to Anthropic's verification programs; not a
  candidate.)*
- 2026-11-10 — **Muse Ember (Meta) — `muse-ember-1.0` — BLOCKED on reachability, same as Muse Wonder.**
  *Released **2026-11-09**; Meta's smallest API model, pitched at high-volume agent work (tool calls, coding
  subtasks, "run tests and make targeted code fixes") under a Muse Wonder planner.* From Meta's own docs:
  **1,048,576 context, 524,288 max output**, reasoning effort **minimal … max, default `max`** (record it —
  a max default is a cost trap), long-context rate above 200K input; API-hosted, **no open weights**.
  Price per secondary coverage **$0.10 in / $0.50 out per 1M** — exactly Haiku 5.5 / GPT-6 Luna list price,
  and Meta claims it ties Haiku 5.5 on the AA index (36) and ~3× it on AutomationBench (37.8 vs 13.9).
  **Not runnable today:** only the Meta Model API and Meta's Muse Code CLI — not `claude` or `codex` — and
  `src/retort/pricing.py` has no Meta entry. Would join the cheap-tier Haiku 5.5 vs Luna 6 comparison if a
  Muse Code runner is ever built (the Muse Wonder entry needs the same runner).
  Sources: [Meta docs](https://dev.meta.ai/docs/muse-ember),
  [Meta blog](https://research.meta.ai/blog/muse-ember),
  [MarkTechPost](https://www.marktechpost.com/2026/11/09/meta-muse-ember-small-agent-model/).
- 2026-11-11 — **Gemini 4 Carbon (Google DeepMind) — `gemini-4-carbon` — now on Google's public API pages;
  REVERSES the 2026-11-06 exclusion ("Fairwind-only, no public API id").** Trackers date the API listing
  **2026-11-10**. Facts from Google's own docs, not a news story: the models page lists **`gemini-4-carbon`**
  beside `gemini-4-argon` as Google's "most capable reasoning model" (complex software engineering, knowledge
  work, cyber defense), **1M context**, max output 65K / 1M (the page lists both), no Stable/Preview badge.
  Pricing page, standard tier per 1M: **$2 in / $10 out (thinking billed as output), cached input $0.10 through
  2026-11-30; $4 / $20 / $0.20 from 2026-12-01**, which is Argon's price. Implicit caching only; **not on the Free
  tier**; Batch/Flex/Priority tiers listed. Effort/thinking levels are **not documented**: find and record them on
  a smoke cell. **Same reachability gate as Argon:** retort drives `claude` and `codex`, no Gemini runner is
  installed, and **`src/retort/pricing.py` has no Gemini entry** (a run would report $0). Any entry also needs the
  intro/standard date split. **Framing:** the frontier tier above Argon at the same intro price, so it is the
  Gemini cell to run if a Gemini runner is ever built. Routine and brazil are saturated for frontier models, so it
  measures cost and clock and argues for the harder-than-brazil task (exp-73). Running before 11-30 gets the intro
  rate. *(Also this cycle: `gpt-6.2-astra` is still unannounced, seen only in Codex usage screenshots and absent
  from OpenAI's model catalog. No new 64GB-fittable open-weight coder. The New Stack AI category still returns
  HTTP 403.)*
  Sources: [Gemini models page](https://aistudio.google.com/docs/models),
  [Gemini pricing](https://aistudio.google.com/docs/pricing),
  [LLM Gateway timeline](https://llmgateway.io/timeline/2026),
  [TestingCatalog (6.2 Astra sighting)](https://testingcatalog.com/gpt-6-2-astra-appears-codex-usage).
- 2026-11-13 — **Gemini 4 Hydrogen (Google DeepMind) — `gemini-4-hydrogen` — BLOCKED on reachability, same gate
  as Argon/Carbon.** *Released **2026-11-12**: Google's fast, cheap Gemini 4 tier, pitched at "everyday coding
  and agentic workflows".* Facts from Google's own launch post and pricing page, not a news story: standard
  tier per 1M **$1.50 in / $7.50 out (thinking billed as output), cached input $0.075** (implicit caching
  only), **flat across the whole 1M context** (no long-context tier) and **no intro/standard date split**,
  unlike Argon/Carbon. Batch/Flex $0.75 / $3.75, Priority $2.70 / $13.50. **First Gemini 4 model with a free
  API tier** (free-tier prompts may be used for training; do not run retort on it). **1M context, decode up
  to 1M tokens** (secondary write-ups say synchronous output caps at 64K; check). Thinking levels
  **low / medium / high (default) / xhigh**: the default is `high`, so set it and record it per CLAUDE.md.
  Vendor-reported **Terminal-Bench 4.1 57%** (Gemini 3.8 Flash 18.2%), AA Intelligence Index 51 at high /
  54 at xhigh (Argon 50); no SWE-bench or DeepSWE reported. Available in the Gemini API, AI Studio,
  Antigravity (Pro/Ultra) and Android Studio; **Gemini CLI is not mentioned**. **Not runnable today:**
  retort drives `claude` and `codex`, no Gemini runner is installed, and **`src/retort/pricing.py` has no
  Gemini entry**, so a run would report $0. **Framing:** priced between Luna 6 / Haiku 5.5 ($0.10/$0.50)
  and 6.1 Terra ($1/$5) / Sol ($2/$10), and it outscores Argon on Google's own index at a lower price. If a
  Gemini runner is built, **Hydrogen is the cheapest Gemini cell to start with**, and on routine work it
  joins the cheap-tier comparison where pass-proportion is still a live response. *(Also this cycle:
  **ERNIE 5.5 Flash Preview** (Baidu, 2026-11-11) is the 280B-A14B model already excluded 2026-11-10 as
  ERNIE-5.5-Flash-Base, about 140 GB at 4-bit. **Qwen4-Max-Preview** (Alibaba, 2026-11-11) has no
  confirmed open weights, and Max-tier Qwen is far oversized anyway. **Gemini Decision 1** (2026-11-11) is a
  "System One" decision model. **Praxis-1** (Runway, 27B) is a world-action model, not a coder. No new
  64GB-fittable open-weight coder. The New Stack AI category was not reachable this run, so it was covered
  via trackers.)*
  Sources: [Google launch post](https://blog.google/innovation-and-ai/models-and-research/gemini-models/introducing-gemini-4-hydrogen/),
  [Gemini pricing](https://aistudio.google.com/docs/pricing),
  [Artificial Analysis](https://artificialanalysis.ai/models/releases/gemini-4-hydrogen),
  [nocode.mba tracker](https://www.nocode.mba/ai-release-tracker/2026/11).
- 2026-11-18 — **GPT-6.2 Sol (OpenAI) — `gpt-6.2-sol`** — *released **2026-11-17** with 6.2 Astra, in Codex and the
  API ("for day-to-day coding, start with GPT-6.2 Sol"); supersedes the `gpt-6.1-sol` entry above as the Sol to
  measure.* Facts from OpenAI's own model page, not a news story: **$2 in / $10 out per 1M, cached input $0.10,
  cache writes $2.50 (30-min) / $5 (12-hour)** — identical to 6.1 Sol; the write is 1.25× input, so the `gpt-6`
  cache-write rule carries over. **1,050,000 context**, 922K max input, 128K max output, knowledge cutoff
  2026-06-01. Long-context tier: >272K input bills 2× input/cache and 1.5× output (not modelled in `pricing.py`).
  Reasoning effort: the API **rejects `none`**; OpenAI's guide says start at `medium` and use `low` in place of
  `none`/`minimal` — the full ladder is not listed, so find it on a smoke cell and record it. Standard / Fast /
  Batch / Ultrafast tiers exist; Ultrafast and Fast ids/prices were not on the pages checked, so pin Standard.
  Reachable as `codex exec --model gpt-6.2-sol -c model_reasoning_effort=…`; the minimum codex-cli version is not
  stated — the installed 0.167.2 predates the release, so prove the id resolves on a smoke cell (cf. the 0.156.1
  `gpt-6.1-sol` rejection). **⚠ `gpt-6.2-sol` is NOT in `src/retort/pricing.py`** (checked 2026-11-18;
  `normalize_model` does not fall back to `gpt-6.1-sol`, so it returns `None`) — a run today reports **$0** and
  corrupts the cost columns. Add `TokenPrice(2.00, 0.10, 10.00)` before any cell. **Framing:** same price as
  6.1 Sol, so a matched 6.1 → 6.2 Sol cell is the clean point-release cost/clock question (§2's "is the point
  release more expensive", asked of OpenAI); routine and brazil are saturated for frontier models, so it measures
  cost and clock. Run isolated (per-run `CODEX_HOME`) and always pass `-m` explicitly.
  Sources: [OpenAI model page](https://developers.openai.com/api/docs/models/gpt-6.2-sol),
  [Using GPT-6.2 guide](https://developers.openai.com/api/docs/guides/latest-model),
  [OpenAI announcement](https://openai.com/index/introducing-gpt-6-2-astra-sol/),
  [Codex usage write-up](https://flaviocopes.com/gpt-6-2/).
- 2026-11-18 — **GPT-6.2 Astra (OpenAI) — `gpt-6.2-astra`** — *released **2026-11-17**; OpenAI's new flagship and
  the point release after the `gpt-6-astra` measured in exp-72/73 — and CHEAPER than it.* Facts from OpenAI's own
  model page: **$8 in / $40 out per 1M** (down 20% from 6 Astra's $10/$50), **cached input $0.40** (vs $1.00),
  cache writes $10 (30-min) / $20 (12-hour) = 1.25× input, so the `gpt-6` cache-write rule carries over.
  **1,050,000 context**, 922K max input, 128K max output, knowledge cutoff 2026-05-18; same >272K long-context
  tier (2× input, 1.5× output; not modelled). Effort: rejects `none`, full ladder not published — record it on a
  smoke cell. `codex exec --model gpt-6.2-astra`; same unverified-CLI-version caveat as 6.2 Sol. **⚠ `gpt-6.2-astra`
  is NOT in `src/retort/pricing.py`** — `normalize_model` returns `None`, so a run reports **$0**; add
  `TokenPrice(8.00, 0.40, 40.00)` before any cell, and do not reuse the `gpt-6-astra` row (cached rate 2.5× too
  high). **Framing:** 6 Astra was ~3.2× cheaper than Opus 5 on brazil at low (exp-73); 6.2 is 20% cheaper on
  list and 60% cheaper on cache reads, which dominate agentic runs — a matched brazil cell vs exp-73 answers
  whether the point release moves cost/clock. Brazil is saturated (1.00 for every frontier model), so it is
  another argument for the harder-than-brazil task; at $40/M output, size any grid from one smoke cell's cost.
  *(Also this cycle: **MAI Code 2 / MAI Code 2 Flash** (Microsoft, 2026-11-17) — coding-targeted but closed
  weights and not reachable via `claude` or `codex`. **Qwen4-Max** (Alibaba, 2026-11-16) — no confirmed open
  weights, Max-tier, far oversized. **Hy4 flash** (Tencent, 2026-11-16, 12B active of an undisclosed total) —
  general productivity, no open-weight size published; re-check if a sub-40 GB build appears.
  **SenseNova-Loop-9B-Preview** (SenseTime, Apache 2.0, released 2026-10-30, ~9B stored / ~14.6B effective via
  looped layers) — a general multimodal model with coding/tool use among its uses, not coding-specialised; it
  fits trivially, so it is a borderline gap entry alongside Nanbeige4.2-3B (also looped) if the far end of the
  size axis is ever run. **Muse Spark Open / Beam / GLM-5.3 Prime** re-listed on trackers 2026-11-16/17 — already
  excluded. No new 64GB-fittable open-weight coder. The New Stack AI category still returns HTTP 403; covered via
  trackers.)*
  Sources: [OpenAI model page](https://developers.openai.com/api/docs/models/gpt-6.2-astra),
  [OpenAI announcement](https://openai.com/index/introducing-gpt-6-2-astra-sol/),
  [OpenAI Devs on X](https://x.com/OpenAIDevs/status/2122752256923873753),
  [nocode.mba tracker](https://www.nocode.mba/ai-release-tracker/2026/11),
  [LLM Gateway timeline](https://llmgateway.io/timeline/2026),
  [SenseNova-Loop-9B](https://technode.com/2026/11/02/sensetime-open-sources-9-billion-parameter-ai-model-that-reuses-layers-for-deeper-processing/).
- 2026-11-19 — **Gemini 4 Neon (Google DeepMind) — `gemini-4-neon` — BLOCKED on reachability, same gate as
  Argon/Carbon/Hydrogen.** *Released **2026-11-18**: a mid-tier Gemini 4 model between Carbon (heavy, long-horizon)
  and Hydrogen (fast, everyday), pitched at "complex software engineering, knowledge work, and science workflows"
  with "fast end-to-end task completion".* Facts from Google's own models and pricing pages, not a news story:
  **`gemini-4-neon`**, **1M context**, max output listed as both 64K and 1M (same ambiguity as Carbon; check),
  text/image/audio/video/PDF input, no Stable/Preview badge. Standard tier per 1M **$3 in / $15 out (thinking
  billed as output), cached input $0.15**, implicit caching only; Batch/Flex $1.50 / $7.50, Priority $5.40 / $27;
  **no free tier** and **no intro/standard date split** (unlike Argon/Carbon). Thinking levels are **not
  documented** on either page; find them on a smoke cell and record them per CLAUDE.md. Google's coding pitch:
  multi-file debugging and refactoring across large repos, and acting as an orchestrator for parallel Hydrogen
  sub-agents in Antigravity. Vendor-reported: first on the Artificial Analysis Coding Agent Index (~58.6), and
  "50–80% lower cost per task" than top competitors (Google's own comparison). Available in the Gemini API, AI
  Studio, Gemini for business, Antigravity (paid) and the Gemini app (Pro/Ultra); **Gemini CLI is not
  mentioned**. **Not runnable today:** retort drives `claude` and `codex`, no Gemini runner is installed, and
  **`src/retort/pricing.py` has no Gemini entry**, so a run would report $0. **Framing:** priced 1.5× Sol/Sonnet
  5.5 ($2/$10) and below Opus 5.5 ($4/$20). Once Carbon's intro rate ends on 2026-12-01 (rising to $4/$20), Neon
  is the cheaper Gemini frontier option. Routine and brazil are saturated for frontier models, so a grid would
  measure cost and clock and again argues for the harder-than-brazil task (exp-73). It is the fourth Gemini 4
  model waiting on the same runner. *(Also this cycle: no new 64GB-fittable open-weight coder; **U2-Flash-1118**
  (Unisound, announced 2026-11-18) has no size or weights published; **Rumble-2-Flash** is a 0.5B speech model.
  The New Stack AI category still returns HTTP 403; covered via trackers.)*
  Sources: [Gemini models page](https://aistudio.google.com/docs/models),
  [Gemini pricing](https://aistudio.google.com/docs/pricing),
  [Google for Developers on X](https://x.com/googledevs/status/2123176874818084938),
  [InfoWorld](https://www.infoworld.com/article/4250618/google-launches-gemini-4-neon-touting-lower-costs-for-complex-ai-coding-tasks.html),
  [nocode.mba tracker](https://www.nocode.mba/ai-release-tracker/2026/11).
- 2026-11-21 — **Inkling 2 Mini (Thinking Machines Lab) — `thinkingmachines/Inkling-2-Mini`** — *published
  **2026-11-20**; the first Thinking Machines model small enough for this box (Inkling 2 Small, 594B, was excluded
  2026-11-06), and a second **looped** transformer after Nanbeige4.2-3B, this time at subject size.* **Apache 2.0**,
  **26.4B total / 3.4B active MoE** (8 of 128 experts, pruned from 384), 24 stored layers whose middle 12 run **three
  times with shared weights** (48 layer applications per token, ~5.4B effective active), hybrid local/global attention,
  multimodal (ViT image input — dead weight for retort's text tasks). Context "up to 1M" per the HF card (Tinker reportedly
  caps it at 256K). **Single ~20 GB checkpoint** (experts NVFP4, last four layers MXFP8, rest BF16) and the vendor says it
  runs on **Apple silicon with ≥32 GB** → fits 64GB with plenty of headroom. Vendor-reported agentic coding, against
  candidates already on this list: **SWE-bench Verified 79.2** (Qwen3.8-27B 77.8, Muse Glimmer 76.0), **Terminal-Bench
  2.1 71.6** (Qwen3.8-27B 73.0), **DeepSWE v1.1 48.2** (Qwen3.8-27B 42.2 — the best open model under 100B on it), SWE-bench
  Multilingual 73.7, MCP Atlas 82.7; Artificial Analysis independently scores it level with Qwen3.8-27B (index 20.1).
  **Serving is the gate.** The card lists Ollama and Exo on Apple silicon, llama.cpp via GGUF (Unsloth; 83 community
  quants, none official) and vLLM/SGLang; **no MLX build is mentioned**, and the card itself warns "support for looped
  models in local runtimes is new, and speed varies". The NVFP4 experts are a CUDA format, so an oMLX path needs a convert
  from a BF16 source, and a llama.cpp path needs a build that implements the loop — gate-probe both, and confirm the
  runtime actually executes three passes (a runtime that silently runs one pass would score the 1-pass model: the
  varloop card shows SWE-bench Verified **56.3 at 1 pass vs 78.7 at 3**, DeepSWE 0.7 vs 47.4 — a set-but-not-verified
  parameter of exactly the CLAUDE.md kind). **Not documented anywhere checked:** tool-call format/parser, recommended
  sampling, and the thinking-mode API ("minimum effort does not fully disable reasoning") — smoke-test a real
  `<tool_call>` through Hermes, and set, verify and record sampling and effort. **Why it earns a high slot:** coding
  numbers in the Qwen3.8-27B / Ornith-1.5 bracket at a smaller footprint, a new lineage, and loop count is a new
  compute-per-token axis on fixed weights. The research sibling **`thinkingmachines/TML-d24-varloop-research`** (same
  weights class, trained at 1–5 passes, "not intended for production") would make **pass count a DoE factor** — a
  test-time-compute dial for local models — if a runtime exposes it. Judge priority: alongside Qwen3.8-27B and
  Ornith-1.5, behind them only on serving risk. *(Also this cycle: **bison-1 / groundhog-1** (Baseten, 2026-11-20,
  Gemma 4 31B / 26B-A4B post-trains, MIT) are decision/classification models, same class as Strands Decider — not
  coders. **Ayb-0.5** (Metric AI, 2026-11-20, 0.8B–9B on Qwen3.5) has no card found. "Kimi K3.1 Pro Prime" (one tracker,
  2026-11-20) is unconfirmed and 3T-class like the K3.1 Pro excluded 2026-11-06. No new Track B model or version. The
  New Stack AI category still returns HTTP 403; covered via trackers.)*
  Sources: [Thinking Machines announcement](https://thinkingmachines.ai/news/inkling-2-mini/),
  [HF card](https://huggingface.co/thinkingmachines/Inkling-2-Mini),
  [varloop variant](https://huggingface.co/thinkingmachines/TML-d24-varloop-research),
  [The Next Web](https://thenextweb.com/news/inkling-2-mini-thinking-machines-looped-open-weights-laptop),
  [Artificial Analysis](https://artificialanalysis.ai/models/inkling-2-mini),
  [nocode.mba tracker](https://www.nocode.mba/ai-release-tracker/2026/11),
  [Baseten bison-1/groundhog-1](https://www.baseten.co/blog/meet-bison-1-and-groundhog-1/).
- 2026-11-23 — **Qwen3.8-27B-hermes-adapted (Hugging Face harness-hub) — `harness-hub/Qwen3.8-27B-hermes-adapted`** —
  *published **~2026-11-19/20** (the pi adapter came first on 2026-11-17, OpenCode and Hermes days later); a LoRA trained
  by RL specifically to be the model behind **Hermes Agent**, retort's own local agent, on the already-listed
  **Qwen3.8-27B**.* **Apache 2.0**, **rank-32 LoRA on all linear layers (~300 MB)**, so merged and 4-bit it is just the
  27B base (**~17–19 GB → fits 64GB with enormous headroom**). From the card, all under Hermes Agent (one attempt,
  100 steps, 131,072 context, thinking off, temp 0.8 / top_p 1.0), paired against the base: **Terminal-Bench 2.1 44.7 →
  58.8** (19 newly solved / 7 lost, sign-test p = 0.029), **SWE-bench Pro hard-51 29.4 → 43.1** (p = 0.092), with
  **under 40% of the base's turns** and about half its generated tokens on tasks both solve. With thinking off it
  matches the base *with* thinking at xhigh (58.8 vs 58.8 TB2.1) at **3.5–4.4× fewer tokens** — the cost the JetBrains
  Junie entry flagged (3.8 "needs reasoning … roughly four times slower"). The card also reports thinking-on Hermes
  sessions running out of a 131K window because Hermes resends each turn's reasoning, which matters for our
  `context_threshold` settings. Every evaluation trajectory is published (`harness-hub/harness-adapters-trajectories`).
  **Serving:** upstream documents vLLM `--enable-lora` with `--tool-call-parser qwen3_xml` (our parser family) and a
  merge-then-serve path; neither oMLX nor mainline llama.cpp applies a PEFT adapter usefully, so a cell needs
  `merge_and_unload()` onto `Qwen/Qwen3.8-27B` and a fresh 4-bit convert (record the merged hash), or a community
  GGUF (a GGUF of the merged three-harness **super-adapter** already exists). Inherits the Qwen3.8-27B caveats: Gated
  DeltaNet needs a recent llama.cpp, and smoke-test a real `<tool_call>` through Hermes on the specific quant. **Record
  per CLAUDE.md:** thinking **off** (as trained), sampling temp 0.8 / top_p 1.0 (the training sampling, not Qwen's
  card default), and note the eval ran **without** compaction while retort's stack uses lcm. **Why it earns a top
  slot:** it is the cleanest matched-base probe on the list for a harness-measuring project — same weights, same
  context class, same serving path, with **"post-trained for our exact agent"** as the only variable — and it needs a
  stock Qwen3.8-27B 4-bit cell beside it as the control, which that entry already calls for. A `-pi-adapted` and
  `-opencode` sibling plus the merged super-adapter would make **harness-specialisation a factor** (adapter for Hermes
  vs adapter for another harness, both run under Hermes). *(Also this cycle: **GLM-5.4** (Z.ai, reported 2026-11-23,
  a Loop-Transformer flagship) is live only in Z.ai's Coding Plan/ZCode, weights promised "after safety hardening",
  and it is flagship-class like the 753B GLM-5.2, far oversized — re-check only if a small variant appears. The New
  Stack's 2026-11-21 Nemotron 3 Ultra / Factory Droid story is post-training news on the excluded 550B model, not a
  release. No new Track B model or version since GPT-6.2 Astra/Sol and Gemini 4 Neon. The New Stack AI category
  was reachable this run.)*
  Sources: [HF card](https://huggingface.co/harness-hub/Qwen3.8-27B-hermes-adapted),
  [harness-hub org](https://huggingface.co/harness-hub),
  [super-adapter GGUF](https://huggingface.co/netprojects/Qwen3.8-27B-super-adapter-GGUF),
  [MarkTechPost (pi adapter)](https://www.marktechpost.com/2026/11/18/hugging-face-qwen3-8-27b-pi-adapted-lora/),
  [The New Stack](https://thenewstack.io/nvidia-droid-harness-nemotron/) (2026-11-21),
  [GLM-5.4](https://thenextweb.com/news/zai-glm-5-4-loop-transformer-coding-model).
- 2026-11-25 — **Mellum2.1 Instruct (JetBrains)** — *released **2026-11-25**; the non-reasoning sibling of the
  already-listed **Mellum2.1-12B-A2.5B-Thinking** (2026-10-10 entry), same architecture and the same two RL stages,
  post-trained to answer directly without chain-of-thought for coding-agent tasks.* **Apache 2.0**, **12B total /
  2.5B active MoE** (64 experts, 8 active), **131,072 context**, **~7 GB at 4-bit** → leaves essentially the whole
  64GB free. Ships with the **MTP head** the Thinking release promised ("up to 1.8× faster" generation, vendor
  claim) — a no-draft-model probe for the §3 speculative-decoding lever. **Exact HF repo id not confirmed** at scan
  time (the Thinking repo is `JetBrains/Mellum2.1-12B-A2.5B-Thinking`); GGUF/MLX availability for Instruct not
  confirmed either. **Why list it:** paired with the Thinking variant it is a matched-weights **thinking on/off**
  probe, where tokens and wall-clock are the response — the same question ThinkingCap and the hermes-adapted
  Qwen3.8-27B ask at 27B, asked at the small end. **Caveats:** inherits the Thinking entry's gates — confirm mainline
  llama.cpp/oMLX loads it, smoke-test a real `<tool_call>` through Hermes (the Thinking card documents the `hermes`
  parser), set/verify/record sampling. Benchmarks are JetBrains' own. Judge priority: with Mellum2.1 Thinking,
  alongside the 9Bs, below every 27B–35B coder. *(Also this cycle: **SWE-2.1** (Cognition, announced 2026-11-24, an
  RL post-train of Kimi K3) — closed weights, not reachable via `claude` or `codex`, and its base is 3T-class.
  **MAGI-2** (Sand AI) is video generation; **SenseNova U1.6** already excluded. No new Track B model or version.
  The New Stack AI pages were reachable and carry no model launch through 2026-11-24.)*
  Sources: [JetBrains blog](https://blog.jetbrains.com/ai/2026/11/mellum2-1-instruct-is-out-bringing-faster-answers-for-coding-agents/),
  [nocode.mba tracker](https://www.nocode.mba/ai-release-tracker/2026/11),
  [Mellum2.1 Thinking](https://blog.jetbrains.com/ai/2026/10/mellum2-1-gets-to-work-a-fast-open-model-for-coding-agents/).
- 2026-11-27 — **IQuest-Coder-V1-40B (IQuestLab) — `IQuestLab/IQuest-Coder-V1-40B-Instruct`** — *a gap entry, not a
  last-cycle drop: the technical report is arXiv 2603.16733 (March 2026); it surfaced because Hugging Face Transformers
  5.23.0 (~2026-11-13) added native support for the family.* Coder-specialised **dense** family in 7B / 14B / **40B**,
  each with Base, Instruct and Thinking variants, plus a **40B Loop** (looped-layer) variant. The 40B is 80 layers,
  hidden 5120, 40/8 GQA heads, **128K context**. **~22–24 GB at 4-bit → fits 64GB with plenty of headroom.**
  Reported **SWE-bench Verified 76.2** (secondary source; which 40B variant is not stated). **Licence: the HF card says
  `other` (custom `iquestcoder` licence)**; one mirror says MIT, so read the LICENSE file before use. **Not confirmed
  at scan time:** a GGUF or MLX build, the tool-call format/parser, and recommended sampling. Smoke-test a real
  `<tool_call>` through Hermes, and set, verify and record sampling and thinking mode per CLAUDE.md. **Why list it:** a
  coder-specialised dense ~40B is the dense end of the §3 MoE-vs-dense question at the top of the size bar, and the
  **Loop** variant is a third looped model (after Nanbeige4.2-3B and Inkling 2 Mini); like Inkling, verify the runtime
  actually executes the loop. Dense 40B means slow generation on this M5 Pro (cf. Ripple-65B), so budget the timeout.
  Judge priority below the zero-friction MoEs (Ornith-1.5, Qwen3.8-27B) and alongside Ripple-65B. *(Also this cycle:
  **MiMo-V2.6-Flash-MOPD** (Xiaomi) is a tool-call-repetition fix of the 309B-A15B MiMo-V2.6-Flash already excluded
  2026-09-23, unchanged verdict. **Munin 2.0** (Danish Foundation Models, 2026-11-18, 120B-A12B) is a Danish/English
  general model, ~60 GB at 4-bit, excluded. **Nova 2.0 Omni** (Amazon) is closed and not reachable. Community 4B coder
  fine-tunes (Qwopus3.5-4B-Coder, CCORE-Web-Coder-4B) are too small to be subjects. No new Track B model or version
  since GPT-6.2 Astra/Sol, Gemini 4 Neon and Fable 5.2; The New Stack's 2026-11-27 SWE-2.1 story is the closed model
  already excluded 2026-11-25.)*
  Sources: [HF card](https://huggingface.co/IQuestLab/IQuest-Coder-V1-40B-Instruct),
  [technical report](https://arxiv.org/abs/2603.16733),
  [IDS lab write-up](https://ids-lab-asia.github.io/blog/2026/post-iquest-coder),
  [Transformers 5.23.0](https://freedom.tech/posts/2026-11-13-hugging-face-transformers-5-23-0/),
  [The New Stack](https://thenewstack.io/cognition-swe21-coding-model/).
- 2026-11-30 — **DaisyRose-27B (RadixArk) — `RadixArk/DaisyRose-27B`** — *published **2026-11-18**; missed by the
  scans in between. An RL-only post-train of the already-listed **Qwen3.8-27B** on ~1,200 long-horizon agent tasks
  (sessions up to 1M tokens, >100 tool calls each), with no SFT or distillation.* **Apache 2.0.** It keeps the base's
  architecture, tokenizer, chat template and **262,144 context**, and the card calls it "a drop-in replacement for
  Qwen3.8-27B": 27.8B total (0.46B vision encoder, 0.42B MTP head), Gated DeltaNet 3:1 hybrid. **~17–19 GB at 4-bit
  → fits 64GB with enormous headroom.** Vendor-reported against its own base: **Terminal-Bench 4.1 12.0 vs 5.6**,
  Terminal-Bench 2.1 75.5 vs 73.0, DeepSWE v1.1 46.2 vs 42.2, SWE-bench Pro v2 94.7 vs 91.3, IFBench 82.4 vs 79.5.
  Tool calls use **`--tool-call-parser qwen3_coder`** with the `qwen3` reasoning parser, which is our parser family.
  **Serving:** first-party BF16 / FP8 / NVFP4 (NVFP4 is CUDA-only), and the card links a GGUF plus a matched
  **`RadixArk/Qwen3.8-27B-DSpark`** speculative draft. No MLX build was found. Because the arch is unchanged, the
  Qwen3.8-27B gates are the only ones: Gated DeltaNet needs a recent llama.cpp, an `mlx_lm` convert should be
  routine, and you should smoke-test a real `<tool_call>` through Hermes on the specific quant. **Record per
  CLAUDE.md:** thinking is **on by default**. Recommended sampling is **temperature 1.0 / top_p 0.95 / top_k 20 /
  min_p 0**, which is the temp-1.0 trap, so set, verify and record it. The card also says to send `reasoning_content`
  back each turn, which the hermes-adapted entry above found can exhaust a 131K window. **Why it earns a slot:** it is
  a fourth matched-base probe on Qwen3.8-27B, beside ThinkingCap (shorter thinking), the hermes-adapted LoRA
  (harness-specific RL) and Ternary Bonsai 2 (quant). Here the variable is **generic long-horizon agentic RL**, so
  it pairs with the hermes-adapted LoRA: generic agent RL vs RL for our exact harness, on the same base. It needs the
  stock Qwen3.8-27B 4-bit cell as its control. *(Also this cycle: **Xing4.1-Preview** (China Telecom, 2026-11-25) is
  a 285B-A17B MoE, ~143 GB at 4-bit, so it is oversized; the listed Xing4.0-29B-A4B stays the in-scope Xing entry.
  **FoxBrain v2.1** (Hon Hai, 2026-11-27, 31B) is a Traditional-Chinese enterprise model, not a coder. **Mistral
  Multimodal Embed** (2026-11-30) is an embedding model. **GLM-5.4** still has no published weights, and The New
  Stack's 2026-11-30 GLM-5.4 vs Sonnet 5.5 piece is a comparison, not a release. No new Track B model or version
  since GPT-6.2 Astra/Sol, Gemini 4 Neon and Fable 5.2. The New Stack was read via its RSS feed this run.)*
  Sources: [HF card](https://huggingface.co/RadixArk/DaisyRose-27B),
  [RadixArk blog](https://www.radixark.com/blog/daisyrose-27b),
  [nocode.mba tracker](https://www.nocode.mba/ai-release-tracker/2026/11),
  [Xing4.1-Preview](https://huggingface.co/XingChen-AGI/Xing4.1-Preview),
  [The New Stack](https://thenewstack.io/glm54-vs-sonnet55-coding/) (2026-11-30).
- 2026-12-04 — **Qwen4-35B-A3B (Alibaba) — `Qwen/Qwen4-35B-A3B`** — *published **2026-12-04**, today; the first
  open-weight Qwen4 model at our incumbent's size class, and the direct generational successor to the
  `Qwen3.6-35B-A3B` in the hermes-lcm+35B stack.* **Apache 2.0.** It is the Qwen4 architecture previewed by the
  already-listed Qwen3.8-Flash-Next, scaled down: **35B MoE backbone, ~3–3.8B active** (256 experts, 8 routed + 1
  shared; the card says 3B and the blog says 3.8B), plus a **~20B per-layer n-gram embedding table** and a 2B MTP
  layer, so ~57B total in BF16. 40 layers in a 3:1 Gated DeltaNet / Qwen Sparse Attention hybrid, **1M native
  context**, multimodal input (vision encoder is dead weight for retort). **Fit:** a straight 4-bit of all 57B is
  roughly 28–30 GB (scan's estimate; no source states it), and the n-gram table is the memory-mappable kind the
  Flash-Next entries describe, so resident memory should be lower. It fits 64GB with headroom either way. **Serving
  looks unblocked on both backends, with first-party-adjacent builds on day one:** `ggml-org/Qwen4-35B-A3B-GGUF`
  (Q4_K_M / Q6_K / Q8_0, with MTP speculative decoding via `--spec-type draft-mtp --spec-draft-n-max 3`, a
  no-draft-model probe for §3), and `mlx-community/Qwen4-35B-A3B-oQ4e` / `mlx-community/Qwen4-35B-A3B-4bit-text`.
  The arch needs the llama.cpp Gated DeltaNet + Qwen Sparse Attention + n-gram support from PR #27742 or later, and
  oMLX support for the arch must be confirmed on a load probe. **Benchmarks are thin in text form:** the card's tables
  are images. The HF eval sidebar shows **Terminal-Bench 4.1 21.2** (Artificial Analysis; for scale DaisyRose-27B
  reports 12.0 and Qwen3.8-27B 5.6 on the same benchmark) and **DeepSWE 61.8** (Qwen3.8-27B 42.2, Inkling 2 Mini 48.2
  — the best on this list if it holds). Qwen says it is comparable to or better than Qwen3.8-Flash-Next at a
  fraction of the footprint. No SWE-bench Verified figure was found. **Tool calling:** the card shows the
  transformers `tools=` path, but no vLLM/SGLang `--tool-call-parser` flag was visible in the text checked (the vLLM
  recipe was not read). Smoke-test a real `<tool_call>` through Hermes on the specific quant; `oQ4e` is the class of
  MLX requant that produced the Muse Glimmer false zero. **Record per CLAUDE.md:** thinking is **on by default**
  (`reasoning_effort` default `high`; levels xhigh / high / low / off; `preserve_thinking` on by default, which is the
  reasoning-resend pattern the hermes-adapted entry found can exhaust a 131K window). Recommended thinking sampling is
  **temperature 1.0 / top_p 0.95 / top_k 20**, which is the temp-1.0 trap; non-thinking uses **presence_penalty
  1.5**, which is a penalty of the kind that derailed our tool loop before. Set, verify and record both. **Why it
  earns the top slot:** it is a **generation-change matched-size probe on our exact incumbent** (Qwen3.6-35B-A3B →
  Qwen4-35B-A3B, same active-param class, same serving path), it is zero-convert on both backends, and its DeepSWE
  claim beats every local candidate here. Run it beside the stock 35B already in `master.db`. *(Also this cycle:
  **Step 5** (StepFun, 2026-11-30) is 600B-A27B, served via Together AI only, oversized. **InfiX-V1** (2026-12-01) is
  209B-A14B, oversized and not coding-targeted. **GLM-5.4** is now listed on gateways (2026-12-02) but still has no
  published small-variant weights. **DeepSeek V4.1 Flash 1017 Ultra-fast** (2026-12-03) is a serving tier of the
  excluded 552B MoE. **Molmo 3 / MolmoWeb 2 / DR Tulu 2** (Ai2) are vision, browser-agent and deep-research models,
  not coders. **GPT-6.1 Terra Pro** is a `pro` reasoning mode of the listed `gpt-6.1-terra` (2026-10-26), not a new
  model. No new Track B model or version since GPT-6.2 Astra/Sol, Gemini 4 Neon and Fable 5.2. The New Stack AI
  category returned HTTP 403 this run; covered via trackers.)*
  Sources: [Qwen blog](https://huggingface.co/blog/qwen4),
  [HF card](https://huggingface.co/Qwen/Qwen4-35B-A3B),
  [GGUF](https://huggingface.co/ggml-org/Qwen4-35B-A3B-GGUF),
  [MLX oQ4e](https://huggingface.co/mlx-community/Qwen4-35B-A3B-oQ4e),
  [nocode.mba tracker](https://www.nocode.mba/ai-release-tracker/2026/12),
  [LLM Gateway timeline](https://llmgateway.io/timeline/2026),
  [Step 5](https://llmgateway.io/models/step-5).
- 2026-12-10 — **Muse Ember 1.1 (Meta) — API id unverified (likely `muse-ember-1.1`) — BLOCKED on reachability, same as
  Muse Ember 1.0 / Muse Wonder.** *Released **2026-12-07** per the nocode.mba tracker, which links Meta's own post
  introducing it "for coding and agent workflows"; a point release of the `muse-ember-1.0` entry above (2026-11-10).*
  **Not verified this run:** the exact API id, price, context and effort ladder. No source found states 1.1 figures;
  1.0 was $0.10 in / $0.50 out per 1M (cached ~$0.004), with a long-context rate at ≥200K input, a 1,048,576 context and
  effort minimal … max with default `max`. Read Meta's docs before assuming 1.1 kept them. **Not runnable today:**
  API-hosted with no open weights, reachable only through the Meta Model API and Muse Code, not `claude` or `codex`.
  `src/retort/pricing.py` has no Meta entry, so a run would report $0. **Framing unchanged:** cheap tier at Haiku 5.5 /
  Luna 6 list price; it joins that comparison only if a Muse Code runner is built. *(Also this cycle: **OpenThai 2.1
  Bolt 74B-A9B / E4B** (2026-12-06) is a Thai-tuned derivative of the listed Nemotron 3.5 Bolt, not coding-targeted.
  **Atlantic 27B / Lite 4B** (Krummholz, 2026-12-07, Apache 2.0) are evidence-search models, not coders. **Lumo 2.0
  Max / Lumo Code** (Proton, 2026-12-10) is a product built on the excluded GLM-5.3. **Maximo Atlas 1.6** has no size or
  weights stated. Cohere Transcribe 2, TranscribePsy2, Nano Banana 3, HappyWan, Vernier and Chronos-3 are not coding
  models. The New Stack's 2026-12-10 Qwen4-35B-A3B vs Qwen3.8-27B piece reviews the listed 2026-12-04 release. No new
  Anthropic, OpenAI or Gemini text model or version. The New Stack AI category returned HTTP 403, so it was read via its
  RSS feed, which came back truncated: coverage for 2026-12-04 to 12-08 is partial.)*
  Sources: [Meta blog](https://dev.meta.ai/resources/blog/build-with-muse-ember-1-1),
  [nocode.mba tracker](https://www.nocode.mba/ai-release-tracker/2026/12),
  [The New Stack (Qwen4 comparison)](https://thenewstack.io/qwen4-qwen38-coding-comparison/),
  [OpenThai 2.1 Bolt](https://openthai.ai/en/blog/openthai2p1-bolt-launch).
- 2026-12-18 — **GPT-6.3 Astra (OpenAI) — `gpt-6.3-astra`** — *released **2026-12-11**; the point release after the
  `gpt-6.2-astra` entry above (2026-11-18), itself still unmeasured.* From OpenAI's own model page (via search
  snippets; the page was not fetched in full this run): **$8 in / $40 out per 1M, cached input $0.40**, cache write
  $10 (30-min) / $20 (12-hour) = 1.25× input, so the `gpt-6` cache-write rule carries over. That is **unchanged from
  6.2 Astra**. **1,050,000 context**, 128K max output. The >272K-input long-context tier applies to the whole request
  (one span shows $16 / $60), which `pricing.py` does not model. New: audio input and "persistent reasoning". The
  effort ladder was **not verified**: record it on a smoke cell (6.2 rejected `none`). Reach it with
  `codex exec --model gpt-6.3-astra`. The minimum codex-cli version is not known, and the installed 0.171.0 predates the
  release, so prove the id resolves first. **⚠ `gpt-6.3-astra` is NOT in `src/retort/pricing.py`** (checked
  2026-12-18; `normalize_model` finds no `gpt-6.3` or `gpt-6` key, so it returns `None`). A run today reports **$0**
  and corrupts the cost columns. Add `TokenPrice(8.00, 0.40, 40.00)` before any cell. **Framing:** same list price as
  6.2 Astra, so it supersedes 6.2 as the Astra to measure. A matched cell against exp-72/73's `gpt-6-astra` answers
  the point-release cost/clock question. Routine and brazil are saturated for frontier models, so it measures cost and
  clock. Run it isolated (per-run `CODEX_HOME`) and always pass `-m`.
  Sources: [OpenAI model page](https://developers.openai.com/api/docs/models/gpt-6.3-astra),
  [Using GPT-6.3](https://developers.openai.com/api/docs/guides/latest-model),
  [9to5Mac](https://9to5mac.com/2026/12/11/openai-gpt-6-3-astra-announcement/),
  [The New Stack (vs Fable 5.2)](https://thenewstack.io/gpt-6-3-astra-vs-claude-fable-5-2/).
- 2026-12-18 — **Gemini Helium (Google DeepMind) — `gemini-helium` — BLOCKED on reachability, same gate as
  Argon/Carbon/Hydrogen/Neon.** *Released **2026-12-18**, today, same-day via The New Stack. It **replaces Gemini 4
  Hydrogen** (2026-11-13 entry) after five weeks, at the same price.* Note the id **drops the "4"**: Google's AI
  Studio docs list `gemini-helium`, not `gemini-4-helium`. Per 1M tokens (standard): **$1.50 in / $7.50 out**
  (thinking billed as output), cached input **$0.075**. Batch/Flex $0.75 / $3.75, Priority $2.70 / $13.50.
  **1M context.** Free API tier exists; do not run retort on it, since free-tier prompts may be used for training.
  Thinking levels are **minimal / low / medium (default) / high / xhigh** per a tracker, not Google's page. Verify
  them, then set and record them per CLAUDE.md. Pitched at agentic coding, sub-agents and high-volume work.
  **Not runnable today:** retort drives `claude` and `codex`, no Gemini runner is installed, and **`pricing.py` has no
  Gemini entry**, so a run would report $0. **Framing:** if a Gemini runner is built, Helium replaces Hydrogen as the
  cheapest Gemini cell. It is the fifth Gemini model waiting on that runner.
  Sources: [Gemini API model page](https://aistudio.google.com/docs/models/gemini-helium),
  [The New Stack](https://thenewstack.io/google-gemini-helium-model/),
  [The Next Web](https://thenextweb.com/news/gemini-helium-replaces-hydrogen-google),
  [ai-tldr](https://ai-tldr.dev/releases/google-gemini-helium/).
- 2026-12-18 — **Muse Glimmer 1.5 (Meta) — `meta-models/Muse-Glimmer-1.5-30B`** — *released **2026-12-18**, today,
  same-day via The New Stack; the successor to the already-listed **Muse Glimmer 30B** (2026-08-11 entry).*
  **Apache 2.0**, **30B dense**, natively multimodal (image and video input; the vision half is dead weight for
  retort). **1,048,576 context** per ai-tldr, four times the 1.0's 262K max. Meta says it runs on a **32 GB M4/M5
  Mac** or one RTX 4090, so a 4-bit build (~17–18 GB) **fits 64GB with enormous headroom**. Pitched at agentic
  coding and computer use, with "reliable schema-based tool invocation across extended, multi-turn workflows" and
  **parallel tool calls** in the 1.5 chat format. **Serving:** Meta ships BF16, NVFP4 (CUDA-only), packed INT4 and
  a first-party **`meta-models/Muse-Glimmer-1.5-30B-GGUF`** (Q4_K plus a vision projector and a **DFlash-2
  speculative-decoding drafter** for llama.cpp), plus its own `muse-inference` engine. That drafter is a matched draft
  model for the §3 speed lever. **No official MLX build was confirmed.** RadixArk's MLX repacks are of a vendor GGUF,
  and the search did not show whether they are 1.0 or 1.5. **Gates and recording per CLAUDE.md:** (1) confirm the
  minimum llama.cpp build the GGUF card states. (2) The 1.0's MLX false zero (oQ4e checkpoint that emitted no
  function calls) is the precedent, so smoke-test a real `<tool_call>` through Hermes on the specific quant. One
  community card lists a **`muse` tool-call parser** (SGLang), not our `qwen3_coder`/`hermes` family, so check Hermes
  parses its shape. (3) The 1.0's defaults were **temperature 1.0** and a configurable reasoning effort; re-read the
  1.5 card, then set, verify and record both. **Why it earns a slot:** a same-vendor, same-size generation change on
  a candidate already on this list, with a first-party GGUF and matched drafter. Run it with the 1.0 as its control,
  in the 30B dense slot beside Gemma 4 / Qwen3.8-27B for the §3 MoE-vs-dense question. Benchmarks were not read this
  run; Meta's numbers are vendor-reported either way.
  *(Also this cycle, 2026-12-10 to 12-18:* **Mistral 5 Nano** (`mistralai/NemoChonk-Nano-95B-A7B-Preview`,
  2026-12-17) is a 95.2B-A6.7B MoE, ~48–50 GB at 4-bit, at the exp-62 ceiling and over the bar. Its licence also needs
  a separate agreement for MaaS use or orgs over $1B revenue. **Mistral 5 Flash** (422B-A24B) is far oversized.
  **DeepSeek-V4.1-Flash-1214** (2026-12-14, `deepseek-flash`) is another refresh of the excluded V4.1 Flash, 763B per
  one tracker. **Inkling 2 Mini Base** (2026-12-11) is the base checkpoint of the listed Inkling 2 Mini. **Nanbeige4.3-3B**
  (2026-12-08) is a successor to the listed Nanbeige4.2-3B, headline only; re-check its card if the far end of the
  size axis is run. **ZAYA1.5-8B-Diffusion** (Zyphra, 2026-12-10, 8.8B-A1.3B) is a diffusion LLM, blocked on serving
  like Clover. **Bienenelfe-Mini**, **Nemotron 3.5 Decision 8B**, **Gemini Decision 2**, **Grafana O11y-1 / Gavel-1**,
  **RaDaR** and **Dexter-1** are routing, decision, observability, medical or computer-use models, not coders.
  **Gemini Titanium** is a restricted cyber model. **GPT-Live-1.2** and **Gemini Live Duplex** are voice models.
  **Muse Ember 1.1**'s price is now reported as $0.07 / $0.35 after a free period to 2026-12-15, which updates the
  2026-12-10 entry. No new Anthropic model. Coverage gap: The New Stack's AI category returned HTTP 403 and its RSS
  feeds reached back only to 2026-12-15, so 12-11 to 12-14 was covered via trackers. This heartbeat was 8 days stale
  before this run.)*
  Sources: [Meta blog](https://research.meta.ai/blog/muse-glimmer-1-5),
  [The New Stack](https://thenewstack.io/meta-muse-glimmer-1-5-local/),
  [GGUF](https://huggingface.co/meta-models/Muse-Glimmer-1.5-30B-GGUF),
  [ai-tldr](https://ai-tldr.dev/releases/meta-muse-glimmer-1-5/),
  [Mistral 5 Nano/Flash](https://ai-tldr.dev/releases/mistral-5-flash-nano-preview/),
  [BeevR December list](https://beevr.ai/blog/ai-model-releases-december-2026).
- 2026-12-20 — **Nemotron-Labs Cascade-3 30B-A3B (NVIDIA) — `nvidia/Nemotron-Labs-Cascade-3-30B-A3B`** — *published
  **2026-12-18**; the successor to the already-listed **Nemotron-Cascade-2-30B-A3B** (2026-07-23 entry), post-trained
  from the same `NVIDIA-Nemotron-3-Nano-30B-A3B-Base` with Cascade RL + multi-domain on-policy distillation.*
  **OpenMDW-1.1.** **~31.6B total / ~3B active hybrid Mamba-Transformer MoE** (`nemotron_h`; 52 layers = 23 Mamba + 23
  MoE + 6 attention; 128 routed experts, 6 active + 1 shared), **1,048,576 context** (config limit). **~17–19 GB at
  4-bit → fits 64GB with enormous headroom.** Vendor-reported on the HF card: **SWE-bench Verified 75.7**, SWE
  Multilingual 73.1, SWE-bench Pro v1 59.4, **DeepSWE v1.1 55.4** (Qwen4-35B-A3B 61.8, Inkling 2 Mini 48.2),
  Terminal-Bench 2.1 85.3 / 4.1 18.5 (Qwen4-35B-A3B 21.2, DaisyRose 12.0), LiveCodeBench v6 84.2; the card charts it
  against Qwen3.6-35B-A3B (our incumbent), Qwen3.8-27B, Muse Glimmer, Inkling 2 Mini and Qwen4-35B-A3B. Evaluated
  under mini-swe-agent and **Claude Code 2.1.332**; OpenCode/OpenHands listed as supported harnesses. Tool calls use
  **`--tool-call-parser qwen3_coder`** (our parser family) with a custom `nano_v3` reasoning parser shipped in the repo.
  **Serving is the gate:** the repo ships **BF16 only** and documents vLLM/SGLang/Transformers on Hopper/Blackwell; no
  first-party GGUF or MLX, though HF lists ~54 community quantizations (formats not checked). The `nemotron_h`
  hybrid arch is the same gate recorded for Lightning / Cascade-2 / Bolt — the 2026-10-16 Bolt entry notes an unsloth
  Lightning GGUF with Metal instructions suggests llama.cpp now loads it, so one load probe should settle all four.
  **Record per CLAUDE.md:** recommended sampling is **temperature 1.0 / top_p 0.95 / top_k -1** — the temp-1.0 trap;
  thinking is **on by default** and prior reasoning is **kept in history** by default (`truncate_history_thinking=false`),
  the reasoning-resend pattern the hermes-adapted entry found can exhaust a 131K window — set, verify and record both,
  and smoke-test a real `<tool_call>` through Hermes on the specific quant. **Why it earns a slot:** a 30B-A3B at our
  incumbent's size class with a direct published head-to-head against it and Qwen4-35B-A3B, a non-Qwen lineage, and a
  matched-base pair with Cascade-2 (RL-recipe generation as the variable). Judge priority: beside Qwen4-35B-A3B once
  the `nemotron_h` serving probe passes. *(Also this cycle, 2026-12-19/20: **INTELLECT-4** (Prime Intellect,
  2026-12-18, open weights) is 284B-A13B, ~142 GB at 4-bit, oversized. **GPT-Live-1.2**, **Inkling Interaction**,
  **Muse Realtime Voice** are voice/realtime models; **Koa Decisions** (Salesforce) is a decision model; Anthropic's
  **Rattle** is a programming language, not a model. Codex CLI 0.179.0 and Claude Code 2.1.352/.353 shipped with no new
  model ids. No new Anthropic, OpenAI or Gemini text model or version beyond the listed Gemini Helium and GPT-6.3 Astra.
  The New Stack AI category returned HTTP 403; its RSS feed was read and covers through 2026-12-20.)*
  Sources: [NVIDIA research page](https://research.nvidia.com/labs/nemotron/nemotron-cascade-3/),
  [HF card](https://huggingface.co/nvidia/Nemotron-Labs-Cascade-3-30B-A3B),
  [nocode.mba tracker](https://www.nocode.mba/ai-release-tracker/2026/12),
  [INTELLECT-4](https://www.primeintellect.ai/blog/intellect-4).

- 2026-12-23 — **SubQ Savant 1.5 (Subquadratic) — `subq-savant-1.5`** — *released **2026-12-21**; the first non-OpenAI,
  non-Anthropic cloud candidate here whose vendor documents driving it from the **Codex CLI**.* From the vendor's docs
  and launch post: list **$0.10 in / $0.50 out per 1M, cached input $0.01** (exactly Luna 6's row, and Haiku 5.5's
  ≤100K rate), **50% off until 2026-12-27**, and no long-context surcharge. **4M context.** No open weights found. Effort
  **low / high (default) / max**; `none` returns 400. Temperature is fixed at 1. Function calling with parallel calls.
  **Reach it with** a custom Codex provider (`base_url = "https://api.subq.ai/v1"`, `wire_api = "responses"`, plus a model
  catalog file). Claude Code needs a translating proxy (LiteLLM or claude-code-router). **Gates:** (1) the docs call 1.5
  "early access", and their Codex guide uses `subq-savant-latest`, which the docs map to **1.4**, so pin
  `subq-savant-1.5` and confirm the id that served the run. (2) It needs a SubQ API key, and retort's per-run `CODEX_HOME`
  must carry the provider block. (3) The guide was tested on codex 0.173; 0.171.0 is the version recorded here.
  (4) **⚠ NOT in `src/retort/pricing.py`** (checked 2026-12-23): a run has no computed cost. Add
  `TokenPrice(0.10, 0.01, 0.50)` and keep it at list price through the discount. Cache-write pricing was not found.
  Reported in the launch post, attributed to Artificial Analysis: Coding Agent Index **51.3** (Haiku 5.5 29.6, Sonnet 5.5
  56.3, Opus 5.5 58.2) and Terminal-Bench 4.1 49.0. **Framing:** a direct cheap-tier rival to **Luna 6 and Haiku 5.5** at
  the same list price, where pass-proportion is still a live response. A routine grid costs very little.
  Sources: [launch post](https://subq.ai/subq-savant-1-5),
  [models and pricing](https://docs.subq.ai/using-the-api/models/),
  [Codex guide](https://docs.subq.ai/cookbook/coding-agents/codex/),
  [Claude Code guide](https://docs.subq.ai/cookbook/coding-agents/claude-code/).
- 2026-12-23 — **Swift-Qwen4-35B-A3B (ukisai) — `ukisai/Swift-Qwen4-35B-A3B`** — *repo created 2026-12-07 per the HF API;
  a fine-tune of the already-listed **Qwen4-35B-A3B** (2026-12-04 entry) for shorter reasoning.* **Apache 2.0**, same
  MoE and n-gram table as the base (57B stored), run at 262,144 context. **Fit:** the card gives Q4_K_M as **33.6 GiB** on
  disk, more than the 28–30 GB the 2026-12-04 entry estimated; that still fits 64GB. Vendor-reported against its own
  base: **Terminal-Bench 2.1 77.1 vs 70.1 with about 48% fewer tokens**, DeepSWE v1.1 53.4 vs 52.2, LiveCodeBench 72.2 vs
  65.0. (That base DeepSWE figure is below the 61.8 the 2026-12-04 entry quotes, so do not mix the two sources.)
  **Serving:** first-party GGUF and **MLX 4/6/8-bit** builds. oMLX or llama.cpp must support the Qwen4 arch, the same gate
  as the base. The card documents vLLM's **`qwen4` tool-call parser**, not `qwen3_coder`, so smoke-test a real
  `<tool_call>` through Hermes. **Record per CLAUDE.md:** sampling is **temperature 1.0 / top_p 0.95 / top_k 20** (the
  temp-1.0 trap) and effort defaults to `xhigh`. **Why it earns a slot:** the ThinkingCap question asked on our
  incumbent's successor, with tokens and wall-clock as the response. It needs a stock Qwen4-35B-A3B cell as control.
  Sources: [HF card](https://huggingface.co/ukisai/Swift-Qwen4-35B-A3B),
  [MLX 4-bit](https://huggingface.co/ukisai/Swift-Qwen4-35B-A3B-MLX-4bit),
  [GGUF](https://huggingface.co/ukisai/Swift-Qwen4-35B-A3B-GGUF).
- 2026-12-23 — **Ternary Bonsai 2.5 27B (PrismML) — `prism-ml/Ternary-Bonsai-2.5-27B-GGUF`** — *a gap entry from
  November 2026 (exact day not on the card); the successor to the listed **Ternary Bonsai 2 27B** (2026-09-28 entry), and
  it removes that entry's serving blocker.* **Apache 2.0**, a ternary build of **Qwen3.8-27B**, 262K context,
  **~6–8 GB**. The new **`Q2_0` GGUF runs on stock llama.cpp from b11556** (0.9.0 / b12110 is recorded here), and there is
  an MLX build, `prism-ml/Ternary-Bonsai-2.5-27B-mlx-2bit`. **Older llama.cpp builds load `Q2_0` silently and
  produce garbage**; the `PTQ1_0` / `PQ2_0` files still need PrismML's fork. Vendor-reported agentic coding, 2.5 vs 2.0 vs
  full precision: **SWE-bench Verified 75.6 / 60.8 / 80.6**, Terminal-Bench 2.1 60.1 / 52.8 / 70.8, DeepSWE
  27.0 / 0.0 / 30.1. **Record per CLAUDE.md:** thinking is on, effort defaults to `xhigh` (`low` behaves like `xhigh`),
  sampling is **temperature 1.0 / top_p 0.95 / top_k 20 / min_p 0**, and llama.cpp's own min_p default is 0.05. The card
  names no tool-call parser, so smoke-test one. **Run 2.5 in place of 2.0** as the §3 quant-level probe, measure the
  **stall rate** first, and run the stock Qwen3.8-27B 4-bit control beside it.
  Sources: [HF card](https://huggingface.co/prism-ml/Ternary-Bonsai-2.5-27B-GGUF),
  [MLX 2-bit](https://huggingface.co/prism-ml/Ternary-Bonsai-2.5-27B-mlx-2bit).
- 2026-12-23 — **Matilda Quokka 1 40B (Maincode) — `Maincode/Matilda-Quokka-1-40B` — BLOCKED on serving here** — *repo
  created ~2026-12-14, changelog through 2026-12-21; the first Maincode-lineage candidate.* **Apache 2.0**, **39.1B
  dense** (96 layers), built by joining pretrained layers from two Qwen 27B-class models with a new relay layer. 262,144
  context configured, though long-context quality is unmeasured. A Q4_K_M GGUF ships with no size on the card: **~22–24 GB
  estimated, fits 64GB**. Vendor-reported: **SWE-bench Verified 73.8** (Qwen4-35B-A3B 72.6 on its harness), Terminal-Bench
  2.1 71.2, SWE-bench Pro 62.9 (Qwen4-35B-A3B 75.2). Tool calls use **`qwen3_coder`**, our parser family. **The gate:**
  stock llama.cpp, Ollama and LM Studio fail with `unknown model architecture: 'quokka'`; the GGUF needs Maincode's
  patched llama.cpp, and no MLX build is named. Sampling is temperature 1.0 / top_p 0.95 / top_k 20, and the card warns
  that **0.6 loops more often**, which bears on our usual lower-temperature presets. Thinking is on at `xhigh`, with prior
  reasoning preserved. Dense 40B will be slow on this box (see Ripple-65B). Priority: with IQuest-Coder-V1-40B, below the
  MoEs. Re-check when the arch reaches mainline.
  Sources: [HF card](https://huggingface.co/Maincode/Matilda-Quokka-1-40B),
  [GGUF](https://huggingface.co/Maincode/Matilda-Quokka-1-40B-GGUF).
- 2026-12-23 — **Sabi-Noema 1.5 (sabicap) — `sabicap/sabi-noema-1.5` — needs a patched runtime** — *a gap entry (repo
  created ~2026-11-20, updated mid-December); another post-train of the listed **Qwen3.8-27B**, explicitly for agentic
  coding.* **Apache 2.0**, 27B, 262,144 context, **Q4_K_M 16 GB**. It adds a second pass through part of the network
  ("LoopRes"), so it is also a looped model like Inkling 2 Mini. Vendor-reported against its base: **Terminal-Bench 2.1
  78.7 vs 73.0**, DeepSWE 50.4 vs 42.5, SWE-bench Multilingual 77.3 vs 70.0, but lower on LiveCodeBench v6 (87.4 vs 90.3)
  and BFCL v4 multi-turn (55.3 vs 58.0). **The trap:** stock vLLM, SGLang and llama.cpp **silently skip the second pass**
  and serve a weaker model with no error. A cell needs the vendor's llama.cpp patch and proof that the pass runs. No MLX
  build is named. Parser `qwen3_xml` / `qwen3_coder`; sampling temperature 1.0 / top_p 0.95 / top_k 20. Priority: below
  DaisyRose-27B and the hermes-adapted LoRA, which ask similar questions on the same base without a patched runtime.
  *(Also this cycle, not candidates:* **SmolSwarm-9B** (Hugging Face Swarms) is a multi-agent maths model with no coding
  evaluation. **edama-petit-0.1-31b-a3b** (Third Intelligence) is a Japanese/English research preview whose card calls
  its function calling weak. **Loyal 6GB** and **Loyal-Puli-30B** (LoyalAI) are ternary personal assistants, not coders,
  and Puli's licence bars automated workflows with Claude or Claude Code. **Relic-Y2K-20B** knows only pre-2000 text.
  **Perplexity Hydra 1 Flash** (321B) is oversized. **GLM-5.4** weights are on Hugging Face at 754B, oversized. DeepSeek
  V4.1 Flash 1214 Uncensored is a variant of an excluded model. No new Anthropic, OpenAI or Gemini model since the
  2026-12-21 Claude 5.6 pair. The New Stack's AI category returned HTTP 403 to the fetcher and showed no article list in
  the browser pane, so its homepage was read instead, through 2026-12-23, with no further model launch.
  MarkTechPost returned HTTP 403.)*
  Sources: [HF card](https://huggingface.co/sabicap/sabi-noema-1.5),
  [GGUF](https://huggingface.co/sabicap/sabi-noema-1.5-GGUF),
  [nocode.mba tracker](https://www.nocode.mba/ai-release-tracker/2026/12),
  [LLM Gateway timeline](https://llmgateway.io/timeline/2026).

- 2026-12-24 — **Muse-Glimmer-1.5-30B-Coder393-EfficientThink (nerkyor) —
  `nerkyor/Muse-Glimmer-1.5-30B-Coder393-EfficientThink`** — *repo created 2026-12-22; a community RL post-train of the
  listed **Muse Glimmer 1.5 30B** (2026-12-18 entry), the model exp-122 uses as its local rung, aimed at shorter
  reasoning.* **Apache 2.0** (inherited, plus a `USAGE_POLICY.md`), ~28B dense, 1,048,576 context in the GGUF metadata.
  **16.65 GiB at ~5.1 bpw GGUF, 19.15 GiB MLX `oQ4e`: fits 64GB.** Self-reported against its base: **37.5% fewer thinking
  tokens** on a 798-item suite at about equal accuracy (731 vs 732 correct), LiveCodeBench subset 96/100 vs 93/100. **No
  SWE-bench, Terminal-Bench or tool-use result**, so whether the saving survives an agent loop is unknown. **Serving:**
  the GGUFs are custom quants and need a llama.cpp that supports the Muse Glimmer 1.5 arch. The MLX builds were never run
  on a Mac by the author, and an `oQ4e` build is what gave Muse Glimmer 1.0 its false zero. Tool calls use Muse's own
  `<atem:function_calls>` format, so smoke-test a real one through Hermes. **Record per CLAUDE.md:** the author evaluated at
  temperature 1.0 / top_p 0.95 / top_k 20 with effort `xhigh` (the template default) and does not call those recommended
  settings. **Why it earns a slot:** Muse decodes at only ~17.7 tok/s here, so fewer thinking tokens is the lever that
  matters most for it. Run it against stock Muse Glimmer 1.5 on the same quant scheme, with tokens and wall-clock as the
  response. Pull only the files needed; the whole repo is about 309 GB.
  Source: [HF card](https://huggingface.co/nerkyor/Muse-Glimmer-1.5-30B-Coder393-EfficientThink).
- 2026-12-24 — **Nemotron-Labs Dory2.0 4B (NVIDIA) — `nvidia/NVIDIA-Nemotron-Labs-Dory2.0-4B-BF16` — BLOCKED on serving,
  re-check** — *released **2026-12-22**; a looped 4B research model, general reasoning and agents rather than
  coder-specialised.* **OpenMDW-1.1**, 4.1B params, 256K context. The BF16 GGUF is 8.24 GB (no 4-bit GGUF listed; roughly
  2.5–3 GB is this scan's estimate), so it fits trivially. Its **loop count K is selectable per request, 1 to 4** (2
  recommended). Vendor-reported **SWE-bench Verified: 47.1 at K=1, 65.5 at K=4**, against Qwen3.5-9B 61.0 and our
  incumbent Qwen3.6-35B-A3B 69.9. Tool calls use **`qwen3_coder`**, our parser family. **The gate:** stock llama.cpp does
  not support it. The card pins a fork (`shan18/llama.cpp`, branch `nemotron-academia`) while upstream PR #32766 is
  pending; no MLX build is named. **Record per CLAUDE.md:** temperature 1.0 / top_p 0.95 (the temp-1.0 trap), thinking on
  by default, and K, with proof that the runtime actually ran K loops. **Why list it:** loop count as a per-request factor
  on fixed weights is the test-time-compute dial the Inkling 2 Mini entry wanted, at a size that is quick to run. Priority:
  with the small models (Nanbeige, the 9Bs), once the PR merges.
  *(Also this cycle, not candidates:* **Hy4.1 flash** (Tencent, announced 2026-12-24, open weights) is 220B total with 12B
  active; even without its 64B Engram table, ~156B is about 78 GB at 4-bit, oversized. **Neutrino-2** (Fermion Research,
  2026-12-23) is a 4.84 GB quant of the listed Inkling 2 Mini that runs only in Fermion's own runtime, under a restricted
  licence. **Qwen4-27B-A3B-Coder** (ManniX-ITA, 2026-12-16) is an untrained expert-prune of the listed Qwen4-35B-A3B,
  27.2 GB at IQ4_XS, with no agentic score. **Smaug-Inkling-2-Mini-3D-Coder-Dial** (Abacus.AI) is tuned only for Three.js
  pages. **DeepSeek V4.1 Flash 1214 Uncensored** is a variant of an excluded model. **Caspian OCR Mini**, **Pangram 4.2**,
  **EverWorld-Omni**, **ZONOS3-Small** and **NeuTTS Mini-1** are OCR, AI-text-detection, video or audio models. **Kimi K3.2
  Flash** still has no weights or API. No new Anthropic, OpenAI or Gemini model since the 2026-12-21 Claude 5.6 pair, which
  exp-123 already measured. The New Stack's AI page was readable in the browser pane; its newest stories, through
  2026-12-23, carry no further model launch.)*
  Sources: [HF card](https://huggingface.co/nvidia/NVIDIA-Nemotron-Labs-Dory2.0-4B-BF16),
  [GGUF](https://huggingface.co/nvidia/NVIDIA-Nemotron-Labs-Dory2.0-4B-GGUF),
  [Hy4.1 flash](https://huggingface.co/tencent/Hy4.1-flash),
  [newaimodels.org December log](https://newaimodels.org/releases/2026-12),
  [llm-releases.com](https://www.llm-releases.com/),
  [The New Stack AI](https://thenewstack.io/ai/).

- 2026-12-25 — **Sage-A1.5-27B (InternScience) — `InternScience/Sage-A1.5-27B`** — *repo created 2026-12-22; from the
  lab behind the listed Agents-A1, and another post-train of the listed **Qwen3.8-27B**.* **Apache 2.0**, 27B dense,
  262,144 context (524,288 via YaRN). First-party **Q4_K_M GGUF** (no size on the card; ~17–19 GB for this base), so it
  **fits 64GB**. No MLX build found. Vendor-reported against its base: **DeepSWE 61.1 vs 42.2**, SWE-bench Pro 62.9 vs
  61.7, SWE-bench Multilingual 78.6 vs 73.8. The card mixes scores copied from other reports with its own runs and does not
  say which is which. Tool calls use **`qwen3_coder`**, our parser family. **Serving:** the card documents vLLM and SGLang
  only, so load-test the GGUF and smoke-test a real `<tool_call>` through Hermes. **Record per CLAUDE.md:** sampling is
  **temperature 1.0 / top_p 0.95 / top_k 20** (the temp-1.0 trap); its "Verification Mode" and "Agentic Orchestration" are
  off by default, so record that they stayed off. **Why it earns a slot:** the largest DeepSWE gain claimed so far on this
  base, beside DaisyRose-27B (46.2) and Sabi-Noema 1.5 (50.4), and no patched runtime is mentioned. It needs the stock
  Qwen3.8-27B 4-bit control.
  Sources: [HF card](https://huggingface.co/InternScience/Sage-A1.5-27B),
  [GGUF Q4_K_M](https://huggingface.co/InternScience/Sage-A1.5-27B-Q4_K_M-GGUF).
- 2026-12-25 — **Mistral 5 Nano at 2.25–3.25 bpw (ISTA-DASLab) —
  `ISTA-DASLab/NemoChonk-Nano-95B-A7B-Preview-GSQ-RCO-GGUF` — REOPENS the 2026-12-18 size exclusion of Mistral 5 Nano** —
  *repo created 2026-12-24; not a new model, a mixed-precision quant (no pruning, no training).* 95.2B total / 6.7B active
  hybrid recurrent MoE, 1M context. The release build needs 56.5 GB on the GPU. These need **38.3 GB (IQ3_S), 35.4 GB
  (IQ3_XXS) or 32.4 GB (IQ2_S)**, plus 1.6 GB of embeddings in system memory, so all three clear the ~48 GB bar and the
  exp-62 ceiling with room for KV cache. Quantizer-reported, one run each: **Terminal-Bench 2.1 87.6 (IQ3_S) vs 86.5 for
  the release build, DeepSWE 1.1 69.9 vs 70.8**; IQ2_S holds 87.6 / 68.1, and below that DeepSWE falls to about 60.
  **Gates:** (1) it needs a llama.cpp "with NemoChonk support", and the card does not say whether that is mainline or a
  fork; (2) no tool-call parser is documented, so smoke-test one through Hermes; (3) low-bit quants are where §3 found
  tool-loop stalls, so **measure the stall rate first**. **Record per CLAUDE.md:** temperature 1.0 / top_p 1.0 / min_p 0.005
  (the temp-1.0 trap), effort low / high (default) / max. **Licence:** modified MIT; a separate agreement is needed for
  model-as-a-service use or company revenue over $1B. **Why it earns a slot:** a new-lineage model in the size class of our
  80B incumbent (~42 GB). Start with IQ3_S.
  Source: [HF card](https://huggingface.co/ISTA-DASLab/NemoChonk-Nano-95B-A7B-Preview-GSQ-RCO-GGUF).
- 2026-12-25 — **Agent-Venus-35BA3B (inclusionAI / Ant Group) — `inclusionAI/Agent-Venus-35BA3B`** — *repo created
  2026-12-22, listed as released 2026-12-24; a general agent post-train of the listed **Qwen4-35B-A3B**, not
  coder-specialised.* **Apache 2.0**, 35B / 3B active plus the base's n-gram table (57B stored), served at 262,144 context.
  **Fits 64GB** by the base's arithmetic (Swift-Qwen4 records a 33.6 GiB Q4_K_M); the card gives no 4-bit size.
  Vendor-reported against its base: Terminal-Bench 2.1 86.7 vs 85.4, **Terminal-Bench 4.1 12.1 vs 5.6**, AutomationBench
  59.8 vs 53.0, OSWorld-Verified 83.1 vs 61.2. **No SWE-bench or DeepSWE row.** (That 5.6 base figure disagrees with the
  21.2 in the 2026-12-04 entry, so do not mix the sources.) **Serving:** community GGUFs exist (bartowski, mradermacher)
  and one 8-bit MLX build; the same Qwen4 arch gate as the base applies. The card uses vLLM's **`qwen4`** tool-call parser,
  not `qwen3_coder`, so smoke-test a real call through Hermes. Recommended sampling and the thinking default are not
  stated: set, verify and record both. Priority: below Swift-Qwen4 and the stock Qwen4-35B-A3B control, as the
  Agents-A1 / Holo4 question (what non-coding agent training does to coding) on the newer base.
  Sources: [HF card](https://huggingface.co/inclusionAI/Agent-Venus-35BA3B),
  [GGUF](https://huggingface.co/bartowski/Agent-Venus-35BA3B-GGUF),
  [llm-releases.com](https://www.llm-releases.com/models/agent-venus-35ba3b).
- 2026-12-25 — **Qwen4-35B-A3B-hermes-adapted (harness-hub) — `harness-hub/Qwen4-35B-A3B-hermes-adapted` — LOW priority:
  its own card shows no reliable gain** — *repo created 2026-12-21; the Qwen4 version of the listed
  Qwen3.8-27B-hermes-adapted (2026-11-23 entry).* **Apache 2.0**, a rank-32 LoRA trained by RL inside **Hermes Agent**
  (0.22.6), our agent. Adapter vs base under Hermes, three runs per task: Terminal-Bench 2.1 at high effort **73.2 vs
  78.2** (95% interval −10.3 to 0.0), SWE-bench Pro hard-51 at high **80.4 vs 77.8** (−3.9 to +9.8); low and xhigh are
  also within noise. So the large gain on Qwen3.8-27B did not repeat here. **Serving:** the only full GGUF is a **60 GB
  Q8_0**, too big for this box. A cell needs a 4-bit build from the merged weights, or the 13.8 MB F16 LoRA file on a
  4-bit base if llama.cpp applies it correctly (untested here). The card says running Hermes straight against llama.cpp
  was not evaluated. Evaluated at temperature 1.0. **More useful than the adapter:** the card's base rows are an outside
  measurement of **stock Qwen4-35B-A3B under Hermes**: Terminal-Bench 2.1 78.7 / 78.2 / 78.9 at low / high / xhigh, which
  suggests effort buys little there and `low` is the setting to try first. Sibling adapters for pi, OpenCode and omp exist.
  *(Also this cycle, not candidates:* **Muse-Glimmer-1.5-30B-GSQ-RCO** (ISTA-DASLab, 2026-12-21) is a requant of the listed
  Muse Glimmer 1.5 at 8.3–10.8 GB on the GPU, with DeepSWE 72.6 at IQ3_S vs 67.3 for BF16 on single runs; it is worth trying
  as a speed lever for that model, since Muse decodes at only ~17.7 tok/s here. **Ling-3.3-flash** (inclusionAI,
  2026-12-24) is 560B-A25B, oversized. **Agent-Venus-125BA6B** has the Qwen3.8-Flash-Next footprint, over the bar at a plain
  4-bit. **LLM-jp-4.2 8B Thinking** (2026-12-25) is a Japanese/English general model with 65K context that its card rates
  level with Qwen3.5-9B. **Olmo-Research-Preview-72B-A4B-Base** (Ai2) is a base model. **MOBIUS-1** is a decision model and
  **TRELLIS.2 Turbo** is image-to-3D. **GLM-5.4**, **Hy4.1 flash**, **Neutrino-2** and **Loyal-Puli** keep their earlier
  verdicts. **Kimi K3.2 Flash** still has no weights or API. No new Anthropic, OpenAI or Gemini model or version since the
  2026-12-21 Claude 5.6 pair. The New Stack's AI category returned HTTP 403; its RSS feed was read in part, through
  2026-12-24, with no model launch beyond Neutrino-2.)*
  Sources: [HF card](https://huggingface.co/harness-hub/Qwen4-35B-A3B-hermes-adapted),
  [GGUF](https://huggingface.co/harness-hub/Qwen4-35B-A3B-hermes-adapted-GGUF),
  [Muse GSQ-RCO](https://huggingface.co/ISTA-DASLab/Muse-Glimmer-1.5-30B-GSQ-RCO-GGUF),
  [llm-releases.com](https://www.llm-releases.com/),
  [newaimodels.org December log](https://newaimodels.org/releases/2026-12),
  [The New Stack feed](https://thenewstack.io/feed/).
- 2026-12-27 — **Muse-Glimmer-1.5-30B-Hermes-Agent-LoRA (AtomicChat) —
  `AtomicChat/Muse-Glimmer-1.5-30B-Hermes-Agent-LoRA`** — *repo created 2026-12-24; a LoRA on the listed **Muse Glimmer
  1.5 30B** (2026-12-18 entry), trained for **Hermes Agent**, our agent.* **Apache 2.0**, 27.9B dense. Ships as a merged
  **9.21 GB GGUF (`IQ2_XXS_S`)**, a 58.8 MB GGUF adapter or a PEFT adapter, so it **fits 64GB** easily. No MLX build is
  named. Author-reported on 12 SWE-bench Verified issues × 2 seeds under Hermes: the merged build passed **15/24 vs 16/24**
  for the base GGUF, and the external adapter **17/24 vs 15/24**. Output tokens fell about 20% and timeouts fell from 10–11
  to 2–4. **Two confounds:** the adapter arms ran with gateway cancellation on and the base arms with it off, and loading
  the GGUF does not enable cancellation. In the card's four-way table the base scored 12/24, the adapter 13, cancellation
  alone 11, and both 14, so no quality gain is shown. **Gates:** it needs a llama.cpp with Muse Glimmer support (the card
  links commit `db116548`), and no tool-call parser is named, so smoke-test a real call through Hermes. **Record per
  CLAUDE.md:** the author ran effort `low`, temperature 0.4, top_p 1, a Q8_0 KV cache and 65,536 context. **Why it earns a
  slot:** it targets our exact agent, and fewer tokens and timeouts matter most on a model that decodes at only ~17.7 tok/s
  here. Test the 58.8 MB adapter against the same base GGUF, with stall rate, tokens and wall-clock as the response. Do not
  stack the adapter on the merged file.
  Source: [HF card](https://huggingface.co/AtomicChat/Muse-Glimmer-1.5-30B-Hermes-Agent-LoRA).
- 2026-12-27 — **Hy4.1 flash at 2.25 bpw (ISTA-DASLab) — `ISTA-DASLab/Hy4.1-flash-GSQ-RCO-GGUF` — BORDERLINE on memory;
  REOPENS the 2026-12-24 size exclusion of Hy4.1 flash** — *repo created 2026-12-26; not a new model, a mixed-precision
  quant of Tencent's 2026-12-24 release.* 220B total: a 155.6B MoE backbone with ~12B active, plus a 63.5B Engram lookup
  table. 1M context. **Only the smallest build is under the ~48 GB bar: `IQ2_XXS` needs 43.66 GB on the GPU** plus 0.74 GB
  of embeddings, before any KV cache; `IQ2_S` needs 53.36 GB, which leaves nothing under exp-62's 54 GB ceiling. Every build
  also needs the **126.72 GB BF16 Engram file**, memory-mapped from SSD, so budget about 171 GB of disk. Quantizer-reported,
  IQ2_XXS vs the BF16 release: LiveCodeBench v6 84.8 vs 83.1, GPQA-Diamond 90.7 vs 92.8. Those runs used dequantized weights
  in vLLM, not the GGUF in llama.cpp. **Terminal-Bench 2.1 and DeepSWE are "to be added", so there is no agentic evidence
  yet.** **Gates:** (1) a llama.cpp with Hy4.1-flash support and the `--ple` option (no minimum build stated); (2) a memory
  probe at our agent's context, plus decode speed with the Engram table paged from SSD; (3) no tool-call parser is named;
  (4) measure the **stall rate** first, as for any ~2-bit build. **Record per CLAUDE.md:** temperature 0.9 / top_p 1.0, effort
  `high` by default. **Licence:** Tencent Hy License 1.0, with commercial terms; read it first. Priority: below Mistral 5 Nano
  at `IQ3_S` (38.3 GB, with agentic numbers). Re-check when the agentic results land.
  *(Also this cycle, not candidates:* **Inkling-2-Mini-Thinkingless** (Ash-Eriga, 2026-12-26) is an untrained weight edit of
  the listed Inkling 2 Mini with no agentic test, and its merged checkpoint has not been benchmarked.
  **Qwen4-35B-A3B-Fable-5-Coding-Distilled** (banyohavlusu23, 2026-12-08) is a 50-step LoRA on 400 traces with no
  evaluation. **Bolt-1-30B** (Akahsizrr, 2026-12-19) is a Q3_K_M post-train of Muse Glimmer 1.5 with no tool-use result, and
  is unrelated to NVIDIA's Bolt. **DeepSeek-V4.1-Flash-1214-GSQ-RCO** (ISTA-DASLab) has a 103.8 GB backbone at its smallest,
  oversized. **Minico M1.1** (350M) is too small, **SherryOmni 1.0** is a speech model and **Veritas Sans** is a font. **Grok
  4.8 / 4.9** are teasers with no release. **Ling-3.3-flash**, **LLM-jp-4.2 8B** and **GLM-5.4** keep their earlier verdicts.
  No new Anthropic, OpenAI or Gemini model or version since the 2026-12-21 Claude 5.6 pair. The New Stack's AI category
  returned HTTP 403; its RSS feed was read through 2026-12-26, with no new launch.)*
  Sources: [HF card](https://huggingface.co/ISTA-DASLab/Hy4.1-flash-GSQ-RCO-GGUF),
  [Hy4.1 flash](https://huggingface.co/tencent/Hy4.1-flash),
  [newaimodels.org December log](https://newaimodels.org/releases/2026-12),
  [nocode.mba tracker](https://www.nocode.mba/ai-release-tracker/2026/12),
  [The New Stack RSS](https://thenewstack.io/feed/).
- 2026-12-28 — **Kimi K3.2 Flash (Moonshot) — `kimi-k3.2-flash` — the API is now LIVE, so it becomes a Track B candidate;
  updates the 2026-12-22 "not a candidate yet" note below** — *announced 2026-12-22.* From Moonshot's API docs: **$0.30 in /
  $1.20 out per 1M, cached input $0.006**; the launch post gives cache writes as $0.30 (5-min) / $0.60 (1-hour).
  **1,048,576 context**, output cap 131,072 by default. Effort **low / medium / high / xhigh / max, default `max`**, and
  thinking cannot be turned off. Moonshot itself says it "tends to overthink" at max, so set and record the effort.
  Temperature 1.0 and top_p 0.95 are fixed; omit them from requests. **No open weights yet** (promised "shortly") and no
  parameter count, so it is not a Track A candidate. **Reach it with** a custom provider, like SubQ: Moonshot documents
  Codex (`base_url = "https://api.moonshot.ai/v1"`, `wire_api = "responses"`) and Claude Code
  (`https://api.moonshot.ai/anthropic`), but **its guides name only other K3 models, not K3.2 Flash**, so neither route is
  confirmed for this id. **Gates:** (1) a smoke cell that proves the id resolves and that tool calls work; (2) a Moonshot API
  key, with the provider block carried in retort's per-run `CODEX_HOME`; (3) **⚠ NOT in `src/retort/pricing.py`** (checked
  2026-12-28): a Codex run has no computed cost. `TokenPrice(0.30, 0.006, 1.20)` covers input, cached and output, but the
  cache-write rule applies only to `gpt-5.6` / `gpt-6` ids, so check how writes are reported. Do not trust Claude Code's own
  cost figure for a non-Anthropic id. Vendor-reported: AutomationBench-AA 76.0, SWE-sweep 13.8; no SWE-bench,
  Terminal-Bench or DeepSWE figure was found. **Framing:** the cheap tier, at 3× Luna 6 / Haiku 5.5 / SubQ on input and 2.4× on
  output, where pass-proportion is still a live response. Run it on the routine grid at `low` against Luna 6.
  *(Updates to listed entries:* **Gemini 4 Argon is retired**: since 2026-12-15 Google routes `gemini-4-argon` to
  `gemini-4-carbon` at Carbon rates ($4 / $20) for existing projects, and new projects cannot call it, so drop Argon from any
  Gemini plan. **Gemini Helium**'s default thinking level is **high** per Google's changelog, not the `medium` a tracker gave
  in the 2026-12-18 entry.
  *Also this cycle, not candidates:* **Qwen4-35B-A3B-Guillotine-160E** (shpongleholic, 2026-12-26) is an untrained expert-prune
  of the listed Qwen4-35B-A3B with no standard coding benchmark. **Qwen4-35B-A3B-dsh-adapted** (harness-hub, 2026-12-25) is
  tuned for the DeepSeek harness, not ours, and shows no reliable gain. **Qwen4-27B-A3B-Coder-Ternary** (ManniX-ITA,
  2026-12-24) does not load in stock llama.cpp and drops LiveCodeBench from 71 to 41. **Ronin-Coder-35B-A3B** has no released
  weights. **Loyal-Puli-1.5-30B** (LoyalAI) has a licence that restricts use with Claude. **sci-LLM-jp-4 8B Thinking** (NII) is
  a Japanese science model and **ETA-RL-27B** (OpenMOSS) is a robot-use agent. **Ling-3.3-flash** (560B) keeps its earlier
  verdict. GPT-6.3 Sol / Luna are rumours only. No new Anthropic, OpenAI or Gemini model or version since the 2026-12-21
  Claude 5.6 pair. The New Stack's AI category returned HTTP 403; its RSS feed was read for 2026-12-21 to 12-28, with no
  further launch.)*
  Sources: [Moonshot quickstart](https://platform.kimi.ai/docs/guide/kimi-k3-2-flash-quickstart.md),
  [launch post](https://www.kimi.ai/blog/kimi-k3-2-flash),
  [LLM Gateway](https://llmgateway.io/models/kimi-k3.2-flash),
  [Codex guide](https://platform.kimi.ai/docs/guide/codex-kimi.md),
  [Claude Code guide](https://platform.kimi.ai/docs/guide/claude-code-kimi.md),
  [Gemini changelog](https://aistudio.google.com/docs/changelog),
  [The New Stack RSS feed](https://thenewstack.io/feed/).
- 2026-12-30 — **Muse-Glimmer-1.5-30B-Fable-Coder (Rumiii) — `Rumiii/Muse-Glimmer-1.5-30B-Fable-Coder` — LOW priority: its
  card reports no benchmark at all** — *a community GGUF of it was created 2026-12-30; the model repo's own date was not
  checked. A coding-agent fine-tune of the listed **Muse Glimmer 1.5 30B** (2026-12-18 entry).* **Apache 2.0**, plus Meta's
  usage policy. ~29.6B dense including the vision encoder, with the base's 1M context. Trained on `nvidia/Open-SWE-Traces`
  for Python repository work in agent loops: explore, edit, run commands, run tests. Despite the name, the card says it is
  not distilled from an Anthropic model. **Fit:** BF16 is ~60 GB; a 4-bit build should match the base's ~17–18 GB, so it
  **fits 64GB**, but no quant size was read. **Serving:** a GGUF exists (mradermacher); no MLX build was confirmed. The card
  documents vLLM with **`muse_glimmer`** tool-call and reasoning parsers, not our parser family, so smoke-test a real call
  through Hermes. **Record per CLAUDE.md:** temperature 1.0 / top_p 0.95 / top_k 64 (the temp-1.0 trap), and effort, where
  the card recommends `high` or `xhigh` for coding. That is costly on a model that decodes at only ~17.7 tok/s here. **Why
  list it:** a matched-base probe of coding post-training on Muse. Run it only against a stock Muse Glimmer 1.5 cell on the
  same quant scheme, and after the two Muse variants above that publish results (EfficientThink and the Hermes-Agent LoRA).
  *(Also this cycle, not candidates:* **Muse-Glimmer-1.5-30B-Ora** (oracomputing, 2026-12-22) is a requant of the listed Muse
  Glimmer 1.5 at **8.88 GB (2.5 bpw) or 10.74 GB (3.1 bpw)**, with Meta's DFlash-2 drafter. The author reports the 2.5 bpw
  build level with BF16: Terminal-Bench 2.1 74.2 vs 74.2, DeepSWE 68.1 vs 66.4. Those runs used dequantized weights in vLLM,
  not llama.cpp. It was tested on llama.cpp v1.2.0, newer than the 0.9.0 recorded here. Like the ISTA-DASLab requant noted
  2026-12-25, it is worth trying as a speed lever for Muse; measure the stall rate first. **Muse-Glimmer-1.5-30B-STQ-Basalt**
  runs only in the Basalt runtime. **Swift-Qwen4-35B-A3B-Hermes-LoRA-Merged** (deeno13, 2026-12-26) is an attention-only LoRA
  on the listed Swift-Qwen4, BF16 only, whose sole evidence is the author's own 30-task suite (30/30 vs 27/30).
  **Perdix-Coder-30B** (prismdata, 2026-12-29) is a Korean tool-call LoRA on Muse whose card says multi-step agent
  reliability is not established. **Qwen4-35B-A3B-Cyber** (InfronAI, 2026-12-28) is a security-refusal LoRA. **MiniCPM-o 5.5**
  (OpenBMB, 2026-12-29, 35B-A3B) is a live audio-video model with no coding benchmark. **MOBIUS-1 Flash** (vLLM-SR,
  2026-12-28, 9B) is a decision model. **LLaVA-OneVision-2.5**, **Sprout 1.1**, **MAGI-2.5**, **HyDeNovo-1.0**, **Pingo** and
  **Tablextract** are vision, interpretability, video, protein, speech and table-extraction releases. **Ling-3.3-flash**
  (560B) keeps its earlier verdict. **Kimi K3.2 Flash** still has no weights on the trackers read.
  **Update to the 2026-12-18 GPT-6.3 Astra entry:** `gpt-6.3-astra` is now in `src/retort/pricing.py`, and a web-search
  summary says ChatGPT-login Codex needs CLI **0.177.1 or newer**, above the 0.171.0 recorded here. The summary did not name
  its source page, so treat that as unverified and check it on a smoke cell. No new Anthropic or Gemini model or version since the 2026-12-21 Claude 5.6 pair, per their own docs. **Coverage
  gap:** OpenAI's model page and changelogs could not be fetched, so "no new OpenAI model" rests on trackers and a web search.
  The New Stack's AI category refused the fetcher; its RSS feed was read for 2026-12-26 to 12-29, with no model launch. The
  Hugging Face "coder" and "agent" searches reached back only to 2026-12-29, so small repos from 12-26 to 12-28 may be
  missing.)*
  Sources: [HF card](https://huggingface.co/Rumiii/Muse-Glimmer-1.5-30B-Fable-Coder),
  [GGUF](https://huggingface.co/mradermacher/Muse-Glimmer-1.5-30B-Fable-Coder-GGUF),
  [Muse Ora GGUF](https://huggingface.co/oracomputing/Muse-Glimmer-1.5-30B-Ora-GGUF),
  [newaimodels.org December log](https://newaimodels.org/releases/2026-12),
  [nocode.mba tracker](https://www.nocode.mba/ai-release-tracker/2026/12),
  [Claude models](https://platform.claude.com/docs/en/about-claude/models/overview),
  [Gemini changelog](https://aistudio.google.com/docs/changelog),
  [The New Stack RSS feed](https://thenewstack.io/feed/).

- 2026-12-31 — **Qwen4-35B-A3B-Terse-Coder (Shockem) — `Shockem/Qwen4-35B-A3B-Terse-Coder-GGUF` — LOW priority: small
  self-run evaluations only** — *GGUF repo created 2026-12-29; a community fine-tune of the listed **Qwen4-35B-A3B**
  (2026-12-04 entry) for coding with shorter reasoning.* **Apache 2.0.** **Q4_K_M is 38.43 GB on disk, so it fits 64GB**
  under the ~48 GB bar (Q5_K_M is 43.14 GB; Q6_K and Q8_0 are too big). That is more than Swift-Qwen4's 33.6 GiB, so check
  memory at our agent's context. The author claims about half the base's thinking tokens. On the author's own suites, base vs
  Terse: Unseen Blind 37 vs 44 of 52, Real-World 7 vs 10 of 12, WebDev 13 vs 16 of 20, but **Agentic 11 vs 11 of 12** and
  HumanEval+ 151 vs 150 of 164. **No SWE-bench, Terminal-Bench or DeepSWE result**, and the training data and method are not
  stated. **Gates:** (1) it needs a llama.cpp "with qwen4exp support", and the card does not say whether that is mainline;
  (2) the card claims "cleaner tool calling" but names no parser, so smoke-test a real call through Hermes; (3) no MLX build
  is named. **Record per CLAUDE.md:** recommended sampling, thinking default and native context are not stated, so set, verify
  and record all three. **Why list it:** the same question as Swift-Qwen4 (2026-12-23 entry), whether shorter reasoning
  survives an agent loop. Run Swift-Qwen4 first, because it publishes agentic numbers and MLX builds, and use the same stock
  Qwen4-35B-A3B control.
  *(Also this cycle, not candidates:* **Uni-Merge-Qwen4-35B-A3B-General-10in1** (inclusionAI, 2026-12-27) is a training-free
  merge of ten Qwen4-35B-A3B derivatives, several of them listed here. Its Q4_K_M is 41.10 GiB, and the gains it reports over
  the base are small (LiveCodeBench 48.0 to 50.9, BFCL v3 multi-turn 35.1 to 37.8), with no agentic coding result.
  **LastKV-Qwen4-Preview** (Zefan Cai, 2026-12-30) shrinks the base's global KV cache 10× but runs only on a patched vLLM.
  Two repackagings of our 80B incumbent, Qwen3-Coder-Next, cannot run here as shipped: **…-20GB-HEALED** (Spagyria,
  2026-12-30, 19.5 GB) needs its own decoder script and has a restrictive runtime licence, and **…-StrataMoE**
  (Asystemoffields, 2026-12-31) needs a Linux x86 fork of llama.cpp. **Muse-Glimmer-1.5-30B-AgentCoder** (br1-pist,
  2026-12-30) is trained for answering from supplied records, not coding, despite its name. **Gray-Coder-One-14B** (GrayArea
  Labs, 2026-12-29) is a Qiskit specialist on Qwen2.5-Coder-14B. **LFM2.5-8B-A1B-Hermes-Agentic-Coder-Abliterated-v3**
  (DuoNeural) lists a 3,072-token context, too short for an agent loop. **Marlin-4B** (Simeron AI, 2026-12-29) is a general 4B
  model; only a third-party summary was read, and it gives no coding result. **Qwen-Audio-4**, **Qwen-Image-3.5**,
  **LLaDA3.0-Live**, **SeedWorld 1.0** and **Xiaomi-Robotics-2** are audio, image, speech, world-model and robotics releases.
  **Grok 5 beta** (xAI, 2026-12-31) is a teaser for selected users with no public API. **Kimi K3.2 Flash** still has no
  weights. No new Anthropic, OpenAI or Gemini text model or version since the 2026-12-21 Claude 5.6 pair, and this time
  all three vendors' own model or changelog pages loaded, which closes the 2026-12-30 OpenAI gap. Codex CLI 0.180.0
  (2026-12-23) names no new model. **Coverage gaps:** The New Stack's AI category returned HTTP 403, and its RSS feed was
  read for 2026-12-29 to 12-31 only, partly as a summary, with no new launch. The Hugging Face "agent" search reached back
  only to 2026-12-29.)*
  Sources: [HF card](https://huggingface.co/Shockem/Qwen4-35B-A3B-Terse-Coder-GGUF),
  [Uni-Merge](https://huggingface.co/inclusionAI/Uni-Merge-Qwen4-35B-A3B-General-10in1),
  [LastKV](https://huggingface.co/ZefanCai/LastKV-Qwen4-Preview),
  [Qwen3-Coder-Next HEALED](https://huggingface.co/Spagyria/Qwen3-Coder-Next-80B-A3B-20GB-HEALED),
  [StrataMoE](https://huggingface.co/Asystemoffields/Qwen3-Coder-Next-80B-A3B-StrataMoE),
  [newaimodels.org December log](https://newaimodels.org/releases/2026-12),
  [OpenAI changelog](https://developers.openai.com/api/docs/changelog),
  [Claude models](https://platform.claude.com/docs/en/about-claude/models/overview),
  [Gemini changelog](https://aistudio.google.com/docs/changelog),
  [The New Stack RSS feed](https://thenewstack.io/feed/).

- 2027-01-01 — **Agnes-3.1-Flash (Agnes AI) — `Agnes-AI/Agnes-3.1-Flash`** — *repo created **2026-12-31**; the first
  Agnes-lineage candidate, in the same architecture style as the listed Qwen4-35B-A3B and slightly larger.* **Apache 2.0.**
  **~42B MoE backbone / ~4.4B active** (256 routed experts, 8 active + 1 shared; 3:1 Gated DeltaNet / sparse attention), plus
  a 20B n-gram embedding table, a 0.9B MTP module and a vision encoder (dead weight for retort). 1,048,576 context. Layers
  16–27 are a **weight-shared recurrent block**, so it is also a looped model. **Fit:** community GGUFs (Preyazz) are
  **38.74 GB at Q4_K_M, 35.78 GB at IQ4_XS, 31.98 GB at IQ3_M**, each including ~10.5 GiB of n-gram table that the card
  places on the CPU side with `-ot "per_layer_token_embd.weight=CPU"`. Under the ~48 GB bar, but on unified memory that flag
  may not save anything, so probe memory at our agent's context against exp-62's 54 GB ceiling. Vendor-reported against
  Qwen4-35B-A3B: **DeepSWE 1.1 73.5 vs 61.8, Terminal-Bench 4.1 27.9 vs 21.7**. Agnes ran its own numbers on its own harness
  and took the comparators from Artificial Analysis, so this is not a like-for-like test. No SWE-bench Verified row was found.
  **Serving:** the vendor documents only vLLM / Transformers with a bundled `agnes_moe` plugin. The Preyazz card says its
  GGUFs needed a converter patch but no llama.cpp runtime change (tested on b13263, newer than the b12110 recorded here), and
  that OpenAI-style tool calls worked on llama-server with Vulkan. No Metal result was found for the GGUFs. The only 4-bit MLX
  build found (`vanch007/…-Uncensored-oQ4e-mtp`, 39.35 GB) is an **abliterated** variant, so it is not the stock model; it needs
  an oMLX build that aliases `agnes_moe` to `qwen4_exp`, and its author reports 57–70 tok/s decode on an M3 Max.
  **Gates:** (1) upgrade llama.cpp, then confirm the runtime executes the recurrent block, since a silent single pass would
  score a weaker model (see Inkling 2 Mini); (2) smoke-test a real tool call through Hermes, because the vendor ships its own
  parser; (3) measure the stall rate first. **Record per CLAUDE.md:** temperature 1.0 / top_p 0.95 / top_k 20 (the temp-1.0
  trap), thinking on by default, effort `xhigh` by default (also `medium`, `low`). **Why it earns a slot:** the highest DeepSWE
  claim of any local candidate here at this footprint. Priority: after the stock Qwen4-35B-A3B cell, which is its natural
  control; the quants are a day old, so let the builds settle first.
  Sources: [HF card](https://huggingface.co/Agnes-AI/Agnes-3.1-Flash),
  [GGUF](https://huggingface.co/Preyazz/Agnes-3.1-Flash-GGUF),
  [MLX 4-bit, abliterated](https://huggingface.co/vanch007/Agnes-3.1-Flash-Uncensored-oQ4e-mtp).
- 2027-01-01 — **Grok 5 beta (xAI / SpaceX) — `grok-5-beta` — BLOCKED on access; updates the 2026-12-31 "teaser" note** —
  *announced **2026-12-31**; the vendor's docs now list an id and prices.* Under 256K prompt tokens: **$1.00 in / $3.00 out per
  1M, cached $0.10 during the beta; list $2.00 / $6.00 / $0.20**. At 256K and above the rates double. Listed context **576K**;
  a 1M option is to cost 3× standard after the beta. Effort levels are **not documented** on the pages read. No open weights.
  **Not runnable today:** the docs limit API access to "selected enterprise teams during the beta", and neither page mentions
  Codex CLI or Claude Code. The vendor has its own CLI, Grok Build, for which retort has no runner. **⚠ NOT in
  `src/retort/pricing.py`** (checked 2027-01-01), so a Codex-routed run would have no computed cost; use list price, not the
  beta discount, and note that the table has no long-context tier. Vendor-reported: Terminal-Bench 4.1 67.7 (Opus 5.6 73.7,
  GPT-6.3 Astra 66.2), CodeBench 4.1 67.5 (Astra 67.7, Opus 5.6 63.9). **Framing:** Sol / Sonnet input price with cheaper
  output, so the question is cost and clock at matched effort. Re-check at general availability.
  *(Also this cycle, not candidates:* **Xing4.1-Flash** (China Telecom, 2026-12-30) is 285B-A17B, the size already excluded as
  Xing4.1-Preview. **Agnes-3.1-Pro** is ~147B-A8.3B plus a 51B table, ~74 GB at 4-bit for the backbone alone, oversized.
  **River-1-Base** (River AI, 2026-12-31) is a 2.66T base model. **Sage-NCP-Preview-9B-Agent** (InternLM, 2026-12-23, Apache
  2.0) fits but reports below Qwen3.5-9B on coding (Terminal-Bench 2.1 16.5 vs 30.4) and needs a vLLM fork.
  **Rune-Coder-30B-A3B** is a LoRA on Qwen3-Coder-30B that its own card calls statistically indistinguishable from the parent.
  **Muse-Glimmer-1.5-30B-Pi-Coder-Sec-RLVR** (schaoufi, 2026-12-31) is tuned for the Pi agent, not ours, with only a small
  in-house suite (113 to 120 of 126). **Muse-Glimmer-1.5-30B-Ora-1.9bpw** has vLLM / ExLlamaV3 builds only and drops DeepSWE
  from 66.4 to 57.5. **SkyCUA** 27B / 9B are computer-use agents. **HyperCLOVA X OMNI** (NAVER, 2026-12-30) is a multimodal
  announcement with no size or access details. **Kimi K3.2 Flash** still has no weights. Google is doubling Gemini 3.8 / 3.6
  Flash prices, which affects no listed entry. No new Anthropic, OpenAI or Gemini text model or version since the 2026-12-21
  Claude 5.6 pair, per the vendors' own pages. **Coverage gaps:** The New Stack's AI category returned HTTP 403; its RSS feed was
  read through 2026-12-31, with no model launch. Hugging Face searches reached back to 2026-12-29 ("coder") and 2026-12-30
  ("agent"). The 2027-01 tracker pages do not exist yet.)*
  Sources: [Grok 5 announcement](https://spacexsi.com/news/grok-5),
  [Grok model docs](https://docs.grok.com/docs/models),
  [Xing4.1-Flash](https://huggingface.co/XingChen-AGI/Xing4.1-Flash),
  [Agnes-3.1-Pro](https://huggingface.co/Agnes-AI/Agnes-3.1-Pro),
  [Sage-NCP](https://huggingface.co/internlm/Sage-NCP-Preview-9B-Agent),
  [Rune-Coder](https://huggingface.co/vaishnav-kakade01/Rune-Coder-30B-A3B),
  [newaimodels.org December log](https://newaimodels.org/releases/2026-12),
  [nocode.mba tracker](https://www.nocode.mba/ai-release-tracker/2026/12),
  [OpenAI models](https://developers.openai.com/api/docs/models),
  [Claude models](https://platform.claude.com/docs/en/about-claude/models/overview),
  [Gemini changelog](https://aistudio.google.com/docs/changelog),
  [The New Stack RSS feed](https://thenewstack.io/feed/).

- 2027-01-02 — **MiniCPM5-15B-A2.5B (OpenBMB) — `openbmb/MiniCPM5-15B-A2.5B`** — *a gap entry, not a last-cycle drop: the
  repo was created **2026-11-18** and earlier scans missed it; it surfaced in today's Hugging Face trending list. First
  OpenBMB-lineage candidate.* **Apache 2.0**, **15B total / 2.5B active MoE** (160 routed experts, 16 active + 1 shared; 28
  layers), **524,288 context**. First-party **GGUF at 9.12 GB (Q4_K_M) or 16 GB (Q8_0)**, so it **fits 64GB** with most of the
  memory free. Vendor-run: **SWE-bench Verified 68.4, against 67.8 for Qwen3.6-35B-A3B (our incumbent) in the same table**,
  SWE-bench Pro 52.2, Terminal-Bench 2.1 50.2. No DeepSWE figure. (Other entries here quote 69.9 and 73.4 for that incumbent
  from other sources, so do not mix them.) **Serving:** the card says stock llama.cpp **b12847 or later**, newer than the
  b12110 recorded here, so upgrade first. A first-party MLX 4-bit repo exists and runs through **MLX-VLM**; it was not read, and
  oMLX support is unconfirmed. **Gates:** (1) tool calls use the model's own **`minicpm5`** parser, not our `qwen3_coder` /
  `hermes` family, and the card recommends SGLang for tool calling, so smoke-test a real call through Hermes; (2) measure the
  stall rate first. **Record per CLAUDE.md:** thinking is on by default and prior thinking is kept in history; thinking
  sampling is temperature 1.0 / top_p 0.95 / min_p 0 (the temp-1.0 trap). Set min_p explicitly, because the card warns that
  llama.cpp's 0.05 default can cause repetition. It also suggests repetition_penalty 1.05 if needed, the setting that derailed
  our tool loop before. **Why it earns a slot:** it claims our incumbent's SWE-bench score at less than half the parameters, so
  it is a cheap test of how small a local agent model can be. Priority: beside Ornith-1.5-9B among the small models, below the
  27B–35B coders.
  *(Also this cycle, not candidates:* **Neo-Lite-Base** (206B-A4B) and **Neo-Flash-Base** (426B-A7B) (Arcee AI, 2027-01-01,
  OpenMDW-1.1) are pretrained base models and oversized, ~103 GB and ~213 GB at 4-bit; Arcee promises post-trained versions.
  **Ajax-9B** (pewdsiepie, 2026-12-29) is a Qwen3.5-9B fine-tune for the Odysseus app with web-research scores and no coding
  benchmark. **Qwen4-27B-12GB-1M-Gauss8D-Coder-DevEdition** (InVRAM, 2026-12-27) is, despite its name, a build of the listed
  Qwen3.8-27B whose proprietary runtime is offered for Linux and Windows only. **PhaseQwen4-35B-A3B** (2026-12-30) needs a
  patched llama.cpp and **Qwen4-35B-A3B-Strata** (2026-12-04) needs the Strata app; both repackage the listed Qwen4-35B-A3B and
  report no standard coding benchmark. **zen7-coder-35b-a3b** (zenlm, 2026-12-12, mirrored 2027-01-01) has no benchmark, and its
  card says its checksums disagree. **Superintelligence-1** is a 73M research model and **Qwen3.8-27B-Riemann-8K** is a Lean
  prover. **River-1-Base**, **Grok 5 beta**, **Xing4.1-Flash** and **Kimi K3.2 Flash** keep their earlier verdicts. No new
  Anthropic, OpenAI or Gemini text model or version since the 2026-12-21 Claude 5.6 pair, per the vendors' own pages.
  **Coverage gaps:** The New Stack's AI category returned HTTP 403; its RSS feed was read for 2026-12-23 to 2027-01-01, partly as
  a summary, with no further launch. The Hugging Face "coder" search reached back only to 2026-12-29.)*
  Sources: [HF card](https://huggingface.co/openbmb/MiniCPM5-15B-A2.5B),
  [GGUF](https://huggingface.co/openbmb/MiniCPM5-15B-A2.5B-GGUF),
  [Neo-Lite-Base](https://huggingface.co/arcee-ai/Neo-Lite-Base),
  [Ajax-9B](https://huggingface.co/pewdsiepie/Ajax-9B),
  [newaimodels.org January log](https://newaimodels.org/releases/2027-01),
  [OpenAI models](https://developers.openai.com/api/docs/models),
  [Claude models](https://platform.claude.com/docs/en/about-claude/models/overview),
  [Gemini changelog](https://aistudio.google.com/docs/changelog),
  [The New Stack RSS feed](https://thenewstack.io/feed/).

*Not a candidate yet, 2026-12-22, re-check when weights land:* **Kimi K3.2 Flash** (Moonshot, 2026-12-22) — coding- and
agent-capable, 1M context, API planned at $0.30 / $1.20 per 1M. Moonshot promises API access and open weights "in the
coming weeks", but no parameter count is published, so its fit in 64GB is unknown; today it runs only in Kimi's own
products, not via `claude` or `codex`. *Excluded:* **GPT-6.2 Cyber** (new coverage of the limited-access model already
excluded 2026-12-08) and Mistral's **Voxtral 3.1** speech models (2026-12-21). The New Stack's 2026-12-21 "Malicious Qwen4
model on Hugging Face targets coding agents" story is a malware warning, not a release: pull the listed Qwen4-35B-A3B only
from the `Qwen`, `ggml-org` or `mlx-community` repos linked in its entry. The New Stack AI category was readable this run
through the browser pane. Sources: https://www.kimi.ai/blog/kimi-k3-2-flash ·
https://www.nocode.mba/ai-release-tracker/2026/12 · https://llmgateway.io/timeline/2026 ·
https://thenewstack.io/qwen4-hugging-face-malware/

*Excluded 2026-12-21, recorded so it is not re-investigated:* **GPT-Ada** (OpenAI, 2026-12-21 per the nocode.mba
tracker) — a limited-access model for 3D world creation and engineering work, offered only to selected companies
through a "Voyager" program; no public API id, price or `codex` access, same class as GPT-6 Cyber. Not confirmed on
OpenAI's own pages by this scan. No new 64GB-fittable open-weight coder and no new Track B model or version since
Gemini Helium and GPT-6.3 Astra. The New Stack AI category returned HTTP 403; its RSS feed was read through
2026-12-21 and carries no model launch. Sources: https://www.nocode.mba/ai-release-tracker/2026/12#gpt-ada ·
https://openai.com/index/next-generation-game-development/ · https://thenewstack.io/feed/

*Excluded 2026-12-08, recorded so they are not re-investigated:* **Ling-3.2-air** (inclusionAI / Ant Group,
~2026-11-23, MIT, `inclusionAI/Ling-3.2-air`) — 124B-total / ~5.5B-active MoE, roughly 62 GB at 4-bit, which is the
Ling-3.0-flash verdict (no room for context or KV cache); no offloadable n-gram table like Qwen3.8-Flash-Next's, and
its coding evidence is vendor-only (SWE-bench Pro 58.28). **MiniMax M4** (2026-12-03) — 2.74T-total / 66B-active
multimodal MoE, weights "soon", far oversized; API and MiniMax Code only, not reachable via `claude` or `codex`.
**GPT-6.2 Cyber** (OpenAI, ~2026-12-01) — limited-access security model, same class as GPT-6 Cyber. **Gemini 4 Live /
Live Translate** (Google, 2026-12-02) — real-time audio models, not coders. **MedGemma 2** (Google, 2026-12-03) — a
medical model. No new 64GB-fittable open-weight coder and no new Track B model or version since GPT-6.2 Astra/Sol,
Gemini 4 Neon and Fable 5.2. The New Stack AI category returned HTTP 403 this run; covered via trackers. Sources:
https://www.nocode.mba/ai-release-tracker/2026/12 · https://ai-tldr.dev/models/ling-3-2-air/ ·
https://minimax.io/blog/m4 · https://llmgateway.io/timeline

*Excluded 2026-12-02, recorded so they are not re-investigated:* **Amazon Ergo** (AWS re:Invent, 2026-12-01,
open weights under the Amazon Ergo Open-Weights License, coding/agent-targeted) — 1.1T-total / 55B-active MoE,
626 GB even in the default MXFP4 repo, far oversized; also on Bedrock at $1 / $3 per 1M but not reachable via
`claude` or `codex`. **Nemotron 4** (NVIDIA, announced 2026-12-01) — no card or sizes published yet; earlier
reporting puts the flagship at ≥1T, re-check only if a sub-40 GB variant appears. **CellGemma** (Google) — a
cell-biology model, not a coder. No new Track B model or version since GPT-6.2 Astra/Sol, Gemini 4 Neon and Fable
5.2. Sources: https://thenewstack.io/aws-ergo-model/ · https://www.aboutamazon.com/amazon-ergo ·
https://www.cnbc.com/2026/12/01/nvidia-nemotron-4-open-models.html

*Excluded 2026-11-24, recorded so they are not re-investigated:* **Sarvam-105B-1711** (Sarvam AI, 2026-11-22,
open weights, a tool-calling/agentic post-train of Sarvam-105B) — 105B-A10.3B MoE, ~53–55 GB at 4-bit, over the
~48 GB bar and at the exp-62 ceiling; Indian-language focus, not a coder. **Strands Decider v2** (AWS, 2026-11-23,
five Gemma 4-based models) — "System One" decision models, same class as Strands Decider / Clef. **Macaron-V1.1-Venti-Pro**
(Mind Lab, 2026-11-20) — the GLM-5.2-scale Venti line, far oversized. **SenseNova U1.6** (2026-11-24, 8B) — image
model. No new Track B model or version since GPT-6.2 Astra/Sol, Gemini 4 Neon and Fable 5.2; GLM-5.4 still has no
weights. The New Stack AI pages were reachable this run and carry no new model launch. Sources:
https://www.nocode.mba/ai-release-tracker/2026/11 · https://www.llmreference.com/model/sarvam-105b-1711 ·
https://thenewstack.io/aws-strands-decider-v2/

*Excluded 2026-11-10, recorded so they are not re-investigated:* **Hy4 preview weights** (Tencent, now on
Hugging Face as `tencent/Hy4-preview`, Apache 2.0) — 770B-A49B, ~1.4 TiB BF16, far oversized (the 2026-11-06
re-check is closed). **ERNIE-5.5-Flash-Base** (Baidu, 2026-11-05, 280B-A14B pretraining checkpoint) — ~140 GB
at 4-bit and a base model, not a coder. **DeepSeek V4.1 Flash uncensored** (2026-11-09) — a variant of the
excluded 552B MoE. The New Stack AI category still returns HTTP 403; covered via trackers. Sources:
https://www.nocode.mba/ai-release-tracker/2026/11 · https://llmgateway.io/timeline/2026 ·
https://www.eesel.ai/blog/tencent-hy4

*Excluded 2026-11-08, recorded so they are not re-investigated:* **Arete-27B** (Nous Research, ~2026-11-06,
Apache 2.0) — an SFT of the already-listed Qwen3.8-27B aimed at removing state-propaganda framing, not at coding
(Hermes Bench unchanged vs base); nothing a Qwen3.8-27B cell would not already measure. **TwIL-8B** (webAI,
2026-11-04, Granite 4.2 8B base, ~5 GB Q4) — a contest math/code *reasoning* model, no agentic tool-calling
claims, and a **non-commercial** licence. **SWE-2 Flash** (Cognition, 2026-11-04) — coding-targeted but closed
weights and not reachable via `claude` or `codex`. No new Track B model or version (The New Stack AI category
still returns HTTP 403; covered via trackers). Sources: https://www.marktechpost.com/2026/11/07/nous-research-arete-27b-qwen3-8-27b-propaganda-fine-tune/ ·
https://www.marktechpost.com/2026/11/04/webai-twil-8b-reasoning-model/ · https://www.nocode.mba/ai-release-tracker/2026/11 ·
https://www.llm-releases.com/

*Excluded 2026-11-07, recorded so they are not re-investigated:* **Ling-3.2-flash** (Ant Group, 2026-11-05)
— no card or size published yet; its 3.1 predecessor is 560B-A25B (~280 GB at 4-bit), so expect the same
oversized verdict, re-check only if a sub-40 GB variant appears. **Gemini Omni 1.2 Flash** (Google, 2026-11-05)
— video generation, not coding. **Claude Mythos 5.5** — only a website string (2026-11-01) and rumoured Fable 5.5
A/B checkpoints; no release, id or price, re-check. No other new Track A or Track B model (The New Stack AI
category still returns HTTP 403; covered via trackers). Sources: https://www.nocode.mba/ai-release-tracker/2026/11 ·
https://llmgateway.io/timeline/2026 · https://www.testingcatalog.com/anthropic-prepares-to-release-claude-mythos-5-5-model/

*Excluded 2026-11-06, recorded so they are not re-investigated:* **Kimi K3.1 Pro / Highspeed** (Moonshot,
2026-10-23, open weights, "3T-class") and **Inkling 2 Small** (Thinking Machines, 2026-11-05, 594B MoE,
weights pending) — far oversized. **Hy4** (Tencent, 2026-11-04, weights "in the coming days"; its preview was
770B-A49B) — re-check size when weights land. **Nemotron 3.5 Bolt E4B** (NVIDIA, 2026-10-23, 4 GB) — aimed at
conversational agents, not coding. **LFM3** (Liquid, 2026-10-27, 2B-class) — not coding. **Ling-3.1-flash**
weights (2026-10-29) — already excluded 2026-10-03 at ~280 GB. **DeepSeek V4.1 Flash Cyber** (2026-10-29) —
a variant of the excluded 552B MoE. Track B, not candidates: **Gemini 4 Carbon** (Google, 2026-10-28) —
Fairwind-only, no public API id (only `gemini-4-argon` is listed); **GPT-6 Cyber** and **GPT-6 Rosalind
Research** (OpenAI) — limited-access security / life-science models; **Claude Duet** (Anthropic, 2026-10-21)
— a proactive-agent product running on Opus 5.5, not a new model. Note: The New Stack's AI category returned
HTTP 403 to this scan, so it was covered via trackers instead. Sources:
https://www.nocode.mba/ai-release-tracker/2026/10 · https://www.nocode.mba/ai-release-tracker/2026/11 ·
https://llmgateway.io/timeline/2026 · https://smartscope.blog/en/blog/gemini-4-carbon-availability-release-date-differences-argon-2026/

*Excluded 2026-10-21, recorded so it is not re-investigated:* **Mercury 3** (Inception Labs, listed
2026-10-16/19) — a diffusion LLM served only through Inception's own API (trackers: ~$0.10 in / $0.35 out
per 1M, 1M context; no official card verified), **no open weights** and not reachable via `claude` or
`codex`, so it fits neither track. No new Track B model or version (The New Stack AI headlines through
2026-10-20 carry no model launch; DeepSeek's open-sourced inference engine is serving software, not a
model); Nemotron 3.5 Bolt E4B still due 2026-10-23. Sources: https://www.nocode.mba/ai-release-tracker/2026/10 ·
https://lmmarketcap.com/model/inception-mercury-3 · https://thenewstack.io/category/ai/

*Excluded 2026-10-20, recorded so it is not re-investigated:* **MiniMax M3.1 Flash**
(`minimax-m3.1-flash`, listed 2026-10-19) — the GA of the M3.1-Flash-Preview already excluded 2026-10-01;
trackers still report **no open weights** and an undisclosed size (its M3 parent is 428B-A23B, ~214 GB at
4-bit), and it is not reachable via `claude` or `codex`. No new Track B model or version (The New Stack AI
headlines through 2026-10-19 carry no model launch); Nemotron 3.5 Bolt E4B still due 2026-10-23.
Sources: https://llmgateway.io/timeline · https://thenewstack.io/category/ai/

*Excluded 2026-10-19, recorded so it is not re-investigated:* **DeepSeek V4.1 Flash 1017**
(`deepseek-v4.1-flash-1017`, listed 2026-10-17) — a dated checkpoint refresh of the 552B MoE already
excluded 2026-09-23 (~276 GB at 4-bit); unchanged verdict. No new Track B model or version (The New
Stack AI headlines through 2026-10-17 carry no model launch); Nemotron 3.5 Bolt E4B still due 2026-10-23.
Sources: https://llmgateway.io/timeline · https://thenewstack.io/category/ai/

*Excluded 2026-10-18, recorded so they are not re-investigated:* **Jais 3** (IFM / Inception42,
2026-10-15, open weights, six models 0.9B–375B) — an Arabic/English general family, not coding-targeted.
**Beam** (Reflection, weights now published 2026-10-16, Apache 2.0, 501B-A23B) — the 2026-10-07 oversized
verdict stands (~250 GB at 4-bit). **Nemotron 3.5 Bolt E4B** is still due 2026-10-23, not yet out. Track B:
**Muse Wonder** added above; no new Anthropic/OpenAI/Google model or version (codex-cli 0.163.0, 2026-10-16,
is a CLI release). Sources: https://www.nocode.mba/ai-release-tracker/2026/10 ·
https://thenewstack.io/category/ai/

*Excluded 2026-10-16, oversized — recorded because it **closes the standing Muse Spark re-check note**
(2026-08-17 / 2026-09-03 entries below):* **Muse Spark Open** (Meta, weights **2026-10-15** on Hugging
Face as `meta-models/Muse-Spark-Open-816B-A42B`) — the open release of Muse Spark 1.2, the frontier
sibling Muse Glimmer was distilled from; coding/agent-targeted, 1M context, multimodal input, **Muse
Model License** (not open source; attribution and commercial-threshold terms). **816B total / ~42B
active → ~410 GB at 4-bit** (Meta's own local target is two M5 Ultra Mac Studios), so it fails the size
bar; **Muse Glimmer 30B remains the way Meta lineage enters the local leaderboard.** Its companion
**Nemotron 3.5 Super VL** (NVIDIA, 120B-A12B, same day) is ~60 GB at 4-bit — the exp-62 ceiling verdict;
Bolt above is its 64GB-fittable compression. No new Track B model or version since Haiku 5.5 /
GPT-6.1 Sol Ultrafast (already listed). Sources: https://huggingface.co/blog/meta-muse-spark-open ·
https://thenewstack.io/meta-muse-spark-open/

*Excluded 2026-10-11, recorded so they are not re-investigated:* **Underdog Saluki 27B 1.0**
(ConwayResearch, HF trending ~2026-10-10, Apache 2.0) — not a new model: an IQ2-mix 7.89 GB GGUF requant
of the already-listed Qwen3.8-27B, "tuned to keep tool calling intact" (vendor: SWE-bench Verified 30 vs
33 on a 50-issue subset). Same quant-level-probe class as Ternary Bonsai 2 / OrcaSAQ-2; only worth a
cell after the stock Qwen3.8-27B 4-bit baseline exists, and measure the stall rate first. **Rho-1**
(Reka, 2026-10-05, 19B) — an omni text/image/video/robot-action model, not a coder, weights not
confirmed. **Clef-omni** (Cloudflare, 2026-10-09) — another "System One" decision model. No new Track B
model or version (Haiku 5.5 and GPT-6.1 Sol already listed); still blocked: **Gemini 4 Argon** (no
public API id). Sources: https://huggingface.co/ConwayResearch/Underdog-Saluki-27B-1.0 ·
https://www.nocode.mba/ai-release-tracker/2026/10 · https://thenewstack.io/category/ai/

*Excluded 2026-10-07, oversized — recorded so they are not re-investigated:* **Mistral Large 4**
(Mistral, announced 2026-10-06, 1.05T total / 52B active, weights promised end of October) and
**Beam** (Reflection AI, 2026-10-05, 501B-A23B MoE, weights promised October) — ~525 GB and ~250 GB
at 4-bit. No new Track B model or version; still blocked: **Gemini 4 Argon** (no public API id).
Sources: https://www.llm-releases.com/ · https://thenewstack.io/category/ai/

*Excluded 2026-10-05, recorded so it is not re-investigated:* **Kolibri-1** (Aleph Alpha, 2026-10-03,
78B dense, open weights) — a bilingual German/English general model, not coding-targeted, and ~44 GB at
4-bit puts it at the exp-62 memory ceiling. No new Track B model or version (Claude Haiku 5.5 is
rumoured, not released); still blocked: **Gemini 4 Argon** (no public API id). Sources:
https://www.llm-releases.com/ · https://huggingface.co/Aleph-Alpha/Kolibri-1

*Excluded 2026-10-04, recorded so it is not re-investigated:* **Index-Translate-35B-A3B** (Bilibili,
2026-09-30, open weights, 35B-A3B) — fits at 4-bit but is a **translation** model, not a coder (same
class as Hy-MT2-30B-A3B). No new Track B model or version; still blocked: **Gemini 4 Argon** (no public
API id, Fairwind-only). Sources: https://www.llm-releases.com/ · https://llm-stats.com/llm-updates

*Excluded 2026-10-03, recorded so they are not re-investigated:* **Ling-3.1-flash** (Ant Group /
inclusionAI, 2026-09-29, 560B total / ~25B active, weights announced but rolling out after a trial) —
~280 GB at 4-bit, same verdict as Ling-3.0-flash. **Strands Decider 2B** (AWS Strands Labs,
2026-10-02) — another "System One" decision model, same class as Jev / Clef. **GPT-6.1 Sol
Ultrafast** — reported as a `service_tier=ultrafast` on the existing `gpt-6.1-sol` id, not a new model
(unconfirmed reports: ~$12 in / $60 out per 1M, Codex Pro 500 / Enterprise / Edu only); if it ships to
the API it is a speed-tier factor on the already-listed 6.1 Sol entry, and `pricing.py` would need a
tier-aware rate. Still blocked: **Gemini 4 Argon** (no public API id). Sources:
https://www.llm-releases.com/ · https://www.marktechpost.com/ ·
https://aicatchup.com/news/openai-gpt-6-1-sol

*Excluded 2026-10-02, recorded so they are not re-investigated:* **Clef / Clef-flash** (Cloudflare,
2026-10-01, Apache 2.0, 27B on Qwen3.8-27B / 9B on Qwen3.5-9B) — open weights and would fit, but they
are "System One" **decision models** that return probabilities over typed options in one forward
pass (64K context), not code generators — same class as Jev / GLiNER2.5-Decide. Re-checked and still
blocked: **Gemini 4 Argon** (no public API id) and **GPT-6.1 Sol Ultrafast** ("coming days", no id).
Sources: https://blog.cloudflare.com/clef-decision-models/ ·
https://huggingface.co/Cloudflare/clef

*Excluded 2026-10-01, recorded so they are not re-investigated:* **OrcaSAQ-2 27B** (OrcaRouter,
2026-09-28, Apache 2.0) — a 3.21-bpw 12.3 GB mixed-precision quant of the already-listed Qwen3.8-27B
(vendor: SWE-bench Verified 70.0, Terminal-Bench 2.1 58.4), but the format **requires OrcaRouter's
custom vLLM kernel and is explicitly not compatible with llama.cpp or MLX**, so it cannot be served on
this box. **MiniMax-M3.1-Flash-Preview** (2026-09-27) — no open weights. **Cohere Embed Pro Fast** and
**NVIDIA Kumo Tabular** (2026-09-30) — not coding models. Sources:
https://huggingface.co/orcarouter/OrcaSAQ-2-27B · https://www.llm-releases.com/

*Excluded 2026-09-30, recorded so they are not re-investigated:* **Ember-1** (Fireworks, 2026-09-28) —
a post-trained Kimi K3 using ~40% fewer tokens, but **closed weights, Fireworks serverless API only**,
and its base is the 2.8T K3. **Altar-1** (Aikido Security, 2026-09-25) — open weights, but a
*security* model pruned from GLM-5.3 to 328 GB. **Liquid d1** (2026-09-29) — another "System One"
decision model; no code generation. **ZDTaichu5.0-9B** (2026-09-24) — a spatial vision-language model.
OpenAI's DevDay **Decisions API** is an API on Luna, not a new model. Sources:
https://www.marktechpost.com/2026/09/28/fireworks-ai-releases-ember-1-a-post-trained-kimi-k3-that-uses-about-40-fewer-tokens/
· https://www.llm-releases.com/

*Excluded 2026-09-28, recorded so they are not re-investigated:* **Step 5 Preview** (StepFun,
2026-09-20, 600B-A27B, agentic coding) — ~300 GB at 4-bit, and weights not due until 2026-10-15.
**GLM-5.3-FlashX / GLM-5.3 Prime** (Z.ai, 2026-09-18/23) — serving tiers of the already-excluded
320B-A18B GLM-5.3-Flash. **Jev 1.13** (TypeSafe, 2026-09-18), **CLM-8B** (Contrastive-LM,
2026-09-23), **GLiNER2.5-Decide** (Fastino, 2026-09-24) and **Julia 1** (Supersonic Labs,
2026-09-26) — "System One" decision/scoring models that do not generate code. No new Track B frontier
model or version since the 2026-09-22 Sol/Luna/Opus 5.5 drop. Sources:
https://www.marktechpost.com/2026/09/20/stepfun-launches-step-5-preview/ · https://llm-stats.com/llm-updates

*Excluded 2026-09-23, oversized — recorded so they are not re-investigated:* **DeepSeek-V4.1-Flash**
(2026-09-10, **MIT**, 552B total / 8–16B active multimodal MoE, coding- and long-agent-targeted, with
a claimed 4× KV-cache reduction for long agent sessions) — **~276 GB at 4-bit**, roughly four times
what this box holds; same verdict as the DeepSeek-V4-Flash entries above, and DeepSeek still has no
sub-40 GB open coder. **MiMo-V2.6-Pro** (1.02T-A42B, ~510 GB) and **MiMo-V2.6-Flash** (309B-A15B,
~155 GB) — see the 9B entry above; an `mlx-community/MiMo-V2.6-Flash-RL-mxfp4-q8` build exists but the
footprint is the blocker, not the format. **Qwen3.8-Max-0902** (Alibaba) — the same 2.4T-A95B open
weights already excluded 2026-08-15 at ~1.2 TB, re-dated by a September checkpoint refresh; unchanged
verdict. *(Also seen this cycle and out of scope as closed-weight AND not reachable through the
`claude` or `codex` CLIs retort drives: **Grok 4.7** (xAI, 2026-09-21), **MiMo V2.6 Pro/Flash** hosted
API tiers, **Fugu Ultra v2.0 / Fugu Max** (Sakana, 2026-09-11), **Atria Dawn Preview** (2026-09-12).)*
Sources: https://llmgateway.io/timeline ·
https://local-ai-zone.github.io/blog/September_2026_AI_Model_Updates.html

*Excluded 2026-09-05, oversized — recorded so it is not re-investigated:* **Solar Open2-250B**
(Upstage, 2026-08-12, Upstage Solar Licence — an Apache-2.0 derivative permitting commercial use)
— **250B-A15B hybrid-attention MoE**, 1M context, pitched at enterprise agentic work; it surfaced
in this cycle's Hugging Face trending coverage rather than as a new drop. **~125 GB at 4-bit**, so
it fails the size bar by a wide margin — the same verdict as GLM-5.3-Flash. Re-open only if a
sub-40 GB Solar Open2 variant ships. Source: https://huggingface.co/upstage/Solar-Open2-250B

*Excluded 2026-09-03, no open weights — recorded because it **changes the standing Muse Spark
re-check note** above:* **Muse Spark 1.3** (Meta, shipped **2026-09-02** on Meta's API and the Muse
Code CLI) — the frontier sibling Muse Glimmer was distilled from, pitched at long-horizon agentic
coding and claimed competitive with Fable 5.1. **Meta has NOT committed to opening 1.3's weights** —
coverage of the launch says the decision is undecided, while the earlier promise to open **1.2**
still stands. So there are still no weights, no parameter count and no architecture for either
version, and nothing to size. The note above ("re-check when it lands") therefore now applies to
**1.2**, not to the newest release; do not schedule anything on Muse Spark, and re-check only if a
weights drop arrives with a published parameter count. Source:
https://www.theregister.com/ai-and-ml/2026/09/02/zucks-muse-to-spark-joy-with-open-weights-release-soon/
*(Also seen this cycle and out of scope: **Parse 5** (Cohere, 2026-08-27, 2.3B) — proprietary and a
parsing/extraction model, not a coder; **Gemini 3.8 Flash** (Google, 2026-09-02), **Claude Fable 5.1 /
Mythos 5.1** (Anthropic, 2026-09-01) and **Mercury 2.5 Preview** (Inception, 2026-08-31) — all
closed-weight.)*

*Excluded 2026-09-02, oversized — both surfaced in this cycle's roundups as standing "best open
coder" recommendations, so recording them stops the next scan re-investigating:* **Mistral Small 4**
(2026-03-16, Apache 2.0, **119B-A6B MoE**, 256K context — Mistral's first model unifying Magistral
reasoning + Pixtral vision + Devstral agentic coding in one set of weights, so it is genuinely a
coding candidate on every bar except size). **~60 GB at 4-bit** — the same borderline-oversize verdict
as Ling-3.0-flash ("leaves no room for context or KV cache") and Laguna S 2.1 below, and exp-62
([past-experiments](past-experiments.md)) is direct evidence against it on this box: the 42 GB m80 already hit `usage 51.9 GB,
ceiling 54.0 GB` and killed the server. **`Devstral-Small-2-24B-Instruct-2512` (the 2026-08-08 entry
above) remains the way Mistral lineage enters the local leaderboard**; re-open only if a sub-40 GB
Small 4 variant ships. **Kimi K2.7 Code** (Moonshot, 2026-06-12, modified MIT, **1T-A32B**, 262K
context) — ~500 GB at 4-bit, the same verdict as the already-excluded Kimi K3; noted only because
"K2.7 Code" is a *different, smaller-numbered* release than K3 and reads like it might fit.
Sources: https://mistral.ai/news/mistral-small-4/ ·
https://www.marktechpost.com/2026/06/12/moonshot-ai-releases-kimi-k2-7-code-a-coding-model-reporting-21-8-on-kimi-code-bench-v2-over-k2-6/

*Excluded 2026-09-01, oversized and arch-blocked — recorded because it is being loudly
re-promoted right now:* **Laguna S 2.1 (Poolside)** — **118B-A8B MoE**, OpenMDW-1.1, 1M context,
built for agentic coding; weights on Hugging Face. Originally released **2026-07-21**, but a fresh
wave of "the West's most capable open-weight model" coverage on **2026-08-24** put it back at the
top of this cycle's roundups, which is the only reason it surfaced. **It fails on both bars.**
(1) **Size:** ~59–62 GB at 4-bit — the same verdict as the excluded Ling-3.0-flash ("leaves no room
for context or KV cache"), and exp-62 ([past-experiments](past-experiments.md)) is direct evidence against it *on this machine*: the
42 GB m80 already hit `usage 51.9 GB, ceiling 54.0 GB` and killed the server. (2) **Arch:** it is
the same `laguna` architecture as **Laguna XS 2.1**, gate-probed 2026-07-21 and recorded at the top
of this section as BLOCKED — unmerged in mainline oMLX/llama.cpp. The vendor's own sizing target is
a single DGX Spark, not a 64 GB Mac. Re-check only if the `laguna` arch merges upstream *and* a
sub-40 GB variant ships. Sources: https://www.marktechpost.com/2026/07/21/poolside-releases-laguna-s-2-1/
· https://www.hpcwire.com/aiwire/2026/08/24/poolside-launches-laguna-s-2-1-open-weight-coding-model/

*Excluded 2026-09-01, oversized:* **GLM-5.3 / GLM-5.3-Flash** (Z.ai, weights opened 2026-08-28;
Flash is 320B-A18B, MIT, 1M context, coding/agent-targeted) — ~160 GB at 4-bit for the Flash alone,
so the standing GLM size verdict is unchanged; note also that the full GLM-5.3 licence is
hyperscaler-aimed rather than Apache/MIT. **Hy4 preview** (Tencent Hunyuan, 2026-08-28, 770B-A49B,
Apache 2.0, 1M context, long-horizon SWE-targeted) — ~385 GB at 4-bit. **Ling-3.0-flash-Fin**
(inclusionAI, 2026-08-27, 124B-A5.1B) — a *finance*-domain variant of the already-excluded
Ling-3.0-flash, so it fails on both domain and the same ~62 GB size verdict. **Qwen3.8-Flash**
(Alibaba, 2026-08-26) — the **proprietary/API-only** sibling of the open `Qwen3.8-Flash-Next` entry
above; not open weights. **Inkling / Inkling-Small** (Thinking Machines, 2026-07-15 / 07-30,
975B-A41B and 276B-A12B, Apache 2.0) — ~490 GB and ~138 GB at 4-bit. **MiniMax H3** (2026-08-03,
33B) — fits, but it is an omni-modal video/audio generation model, not a coder, and its licence
excludes US/EU commercial use. Recorded so none is re-investigated.
Sources: https://thenewstack.io/category/ai/ · https://www.llm-releases.com/

*Excluded 2026-08-26 (second scan of the day), no open weights:* **OX Alpha** — the anonymous
reasoning/coding model with a 1M context that dominated this cycle's coverage after appearing free on
OpenRouter and OpenCode around 2026-08-23. No vendor, no licence, **no published weights** and no
parameter count, so it fails the open-weights bar outright and cannot be sized; its independently
measured coding results are also mid-table rather than the headline claims. **Seed 2.1 / Seed 2.1
Turbo** (ByteDance, 2026-06-23) — coding- and agent-targeted, but **closed weights, API-only** via
Volcano Engine; ByteDance opens only its smaller `Seed-OSS` line. Recorded so neither is
re-investigated. Sources: https://lmmarketcap.com/model/ox-alpha ·
https://seed.bytedance.com/en/seed2_1

*Excluded 2026-08-26, oversized or out of scope:* **DeepSeek-V4-Flash-Vision-Exp** (2026-08-21,
284B-A13B multimodal MoE, 1M context) — proprietary/experimental *and* ~142 GB at 4-bit, the same size
verdict as the DeepSeek-V4-Flash entry above. **GLM-5.2 Turbo** (Z.ai, 2026-08-17) — a serving variant
of the 743B-A40B GLM-5.2 base, so the GLM-5.3 size verdict applies unchanged. **Hy-MT2-30B-A3B**
(Tencent Hunyuan, 2026-08-20) — fits at 4-bit but is a **machine-translation** model with an 8K
context; not a coding candidate. **Muse Code** (Meta) and the **DeepSeek Harness** remain harnesses,
not models, as already recorded above.

*Excluded 2026-08-18, closed weights and oversized:* **MAI-Code-1-Flash / MAI-Code-1.1-Flash**
(Microsoft, announced 2026-06-02) — Microsoft's first in-house coding model, 71.6% SWE-bench Verified
and shipping in GitHub Copilot, but it is a **137B-A5B closed-weight** MoE (~69 GB at 4-bit even if it
were published), so it fails both bars. Recorded so it is not re-investigated.
Source: https://microsoft.ai/models/mai-code-1-flash/

*Excluded 2026-08-17, out-of-scope rather than oversized:* **Needle 2** (Cactus Compute, weights
2026-08-13, Apache 2.0) — a **45M-parameter** tool-calling / structured-extraction model in a 14 MB
binary with a **256-token sliding window**, built to map a sentence onto a typed function signature on
phones and wearables. It is a tool-call *router*, not a coding model, and could not hold a retort task's
prompt, let alone write code. Source:
https://www.marktechpost.com/2026/08/13/cactus-compute-needle-2-45m-parameter-tool-calling-model/
**Muse Spark 1.2** (Meta) — the frontier sibling that **Muse Glimmer was distilled from**, and Meta has
committed to opening its weights "in the coming weeks"; but as of this scan there are **no weights, no
disclosed parameter count and no licence**, and a model large enough for Glimmer to be its 30B
distillate is very unlikely to fit here. Re-check when it lands and record the size before listing it —
do not schedule anything on it. Source: https://developer.meta.com/ai/models/muse-spark/
*(Also seen and out of scope: **Muse Code** and the **DeepSeek Harness** developer preview, 2026-08-17,
MIT — both are agent harnesses, not models; the DeepSeek one is already noted below and belongs next to
the §4 harness side-branch if that work resumes.)*

*Excluded this scan as too large for 64GB at 4-bit, recorded so they are not re-investigated:*
Kimi K3 (2.8T MoE, 2026-07-27), Inkling-Small (276B-A12B, 2026-08-02 — ~140 GB at 4-bit despite the
"Small" name; its parent Inkling is 975B-A41B), Tencent Hy3 (295B-A21B, 2026-07-06), and Mistral
Leanstral 1.5 (119B-A6B, 2026-07-02 — borderline on size *and* a Lean 4 theorem-prover, not an
agentic coder).

*Also excluded 2026-08-07, same reason:* **DeepSeek-V4-Flash-0731** (284B-A13B, MIT, 2026-07-31 —
~142 GB at 4-bit; its post-training update is explicitly coding/agent-targeted, so it is a shame
rather than an oversight), **Solar Open 2** (Upstage, 250B-A15B, 2026-07-23 — ~125 GB), **Motif-3-Beta**
(314B-A13B, 2026-07 — ~157 GB), and **Laguna S 2.1** (118B-A8B — ~60 GB, borderline *and* the `laguna`
arch is still unmerged upstream, the same blocker that stopped Laguna XS 2.1). Also excluded as
out-of-scope rather than oversized: **Qwen3.7 Flash** and **Qwen3.8 Max** (Alibaba, 2026-07-27 /
2026-08-02) are **closed weights** — Qwen's last open general-purpose release remains Qwen3.6-27B —
and **Antares 1B** (2026-07, security-specialised, not an agentic coder).

*Also excluded 2026-08-08:* **Ling-3.0-flash** (inclusionAI / Ant Group, announced 2026-07-23) —
124B-A5.1B hybrid-linear-attention MoE, coding-targeted, 256K native context, and the only genuinely
last-cycle open-weight coding release this scan found. **~62 GB at 4-bit leaves no room for context
or KV cache on a 64GB box** — the same borderline-oversize call as Laguna S 2.1 above. Weights were
also gated behind a free-API window through 2026-08-03 rather than published at announcement.
Re-open only if a sub-4-bit build with intact tool-calling appears. Source:
https://huggingface.co/inclusionAI/Ling-3.0-flash

*Also excluded 2026-08-09, out-of-scope rather than oversized:* **MiniMax H3 / Hailuo 3.0** (weights
published 2026-08-03, 33B dense and small enough to fit) — it is an **omni-modal video generation
model** (text/image/audio → 4–15 s clips), not a coding LLM, and its licence excludes several
jurisdictions. **Kimi K3** (Moonshot, weights 2026-07-27) is already recorded as oversized above;
noted again only because it dominated this cycle's coverage — ~1.4 TB of MXFP4 weights.
**Soofi S 30B-A3B** (2026-07-15) fits at 4-bit but is a German/English **base** foundation model with
no agentic-coding post-training, so it fails the coding-candidate bar rather than the size bar.

*Also excluded 2026-08-15, too large:* **GLM-5.3** (Z.ai / Zhipu, launched 2026-08-14) — the top
open-weights coding model by Z.ai's own benchmarks, and a genuinely last-cycle drop, but it **reuses
GLM-5.2's 743B-A40B MoE base unchanged and spends everything on post-training** → ~370 GB at 4-bit,
five times what this box holds. Same size verdict as the GLM-5.2 note in the GLM-4.7-Flash entry
above; **GLM-4.7-Flash (30B-A3B) remains the only way this lineage enters the local leaderboard.**
Weights were also staged behind a safety review (~two weeks from launch) rather than published at
announcement. Worth noting as *evidence* rather than as a candidate: a 50% coding gain from
post-training alone, on a frozen base, is the same effect the KAT-Coder / BTL-3 / Macaron matched-base
probes above exist to measure. Source: https://the-agent-report.com/2026/08/glm-5-3-zai-post-training-coding-cyber/
*(Also seen and out of scope: Alibaba's **Qwen3.8-2.4T-A95B** open weights, 2026-08-12 — ~1.2 TB at
4-bit; and DeepSeek's open-sourced plugin-based **agent harness**, 2026-08-13, which is a harness, not
a model — it belongs next to the §4 harness side-branch if that work resumes.)*

*Excluded 2026-08-27 — **OX Alpha is identified, and the reason for excluding it has changed.*** The
2026-08-26 note above excluded it for having "no vendor, no licence, **no published weights** and no
parameter count". That is now out of date: Z.ai revealed OX Alpha as **GLM-5.3-Flash** and published
the weights on **2026-08-26** under **MIT** — 321B total / 18B active multimodal MoE (45 layers, 8 of
288 experts per token, hybrid KDA + sparse MLA attention, native FP8, MTP, 1M context). So it now
clears the open-weights bar and **fails the size bar instead: ~160 GB at 4-bit** (the FP8 repo alone
is 328 GB across 62 shards; BF16 is 643 GB), roughly 2.5× what this box holds. Same verdict as the
GLM-5.3 and GLM-5.2 Turbo notes below — **GLM-4.7-Flash (30B-A3B) remains the only way this lineage
enters the local leaderboard.** Recorded so the corrected reason sticks and it is not re-investigated
when the OX Alpha name resurfaces. Note the "Flash" name is not a size signal in this family:
GLM-4.7-Flash is 30B-A3B, GLM-5.3-Flash is 321B-A18B.
Source: https://thenewstack.io/glm-5-3-flash-chinese-chips/ (The New Stack, 2026-08-26)
— weights: https://huggingface.co/zai-org/GLM-5.3-Flash
— specs: https://recipes.vllm.ai/zai-org/GLM-5.3-Flash

*Also excluded 2026-08-22:* **MiniMax M3** (428B-A23B multimodal MoE, 2026-06-01) — frontier coding and
agentic performance with 1M context, but **~214 GB at 4-bit**, three times what this box holds, and it
ships under MiniMax's own community licence rather than a permissive one. **LFM2.5-DSpark** (Liquid AI,
2026-08-20) — ~300M speculative-decoding drafters, out of scope as *models*, and they draft **only for
LFM2.5-1.2B / 2.6B / 8B-A1B targets**, so they do nothing for the §3 speculative-decoding lever on our
Qwen targets; recorded because it also settles the open question in the LFM2.5-2.6B entry above —
Liquid's own drafters are target-family-locked, which is further reason not to expect LFM2.5 to draft
for the 35B/80B. **Muse Spark 1.2** (Meta) remains re-check-only: shipped 2026-08-05 with weights
promised under a modified Llama Community License, but Meta still publishes **no parameter count and no
architecture**, so there is still nothing to size. Sources:
https://huggingface.co/MiniMaxAI/MiniMax-M3 ·
https://www.marktechpost.com/2026/08/20/liquid-ai-releases-lfm2-5-dspark-draft-models-that-deliver-up-to-3-18x-faster-decoding/

### Swiftlet — a third serving backend (expert streaming), NOT a model  — BUILT, NOT YET SMOKE-TESTED

Added 2026-08-03 (user). [github.com/leonickson1/Swiftlet](https://github.com/leonickson1/Swiftlet) —
Apache 2.0 Swift + Metal runtime that keeps only a small dense core resident and **streams routed MoE
experts from SSD on demand** (`.qpack` containers, fixed-stride expert packing, LFU+recency
eviction). It serves the two models we already benchmark, at **2.6 GB peak RAM (35B) / 4.3 GB peak
RAM (80B)** — 18 GB / 42 GB on *disk*. So it is a `serving.backend` level, not a candidate model:
it belongs next to `omlx`/`llamacpp`, and its real relevance is to the §3 inference-lever sweep.

**BUILT 2026-08-03 (`serving.backend: swiftlet`).** `SwiftletStackManager` in
[`stack_reload.py`](../src/retort/playpen/stack_reload.py) launches `swiftlet-server` on an internal
port and puts the new [`swiftlet_shim.py`](../src/retort/playpen/swiftlet_shim.py) on the public one
to translate tool calls in both directions. 25 unit tests, all offline (no binary, no weights); full
suite 887 passed. `cache_gb` is in the reload signature so a cache sweep actually restarts the
server, and a preset declaring `sampling:` now **raises** rather than running at Swiftlet's built-in
0.7/0.8 behind a provenance record claiming otherwise. See [`docs/configuration.md`](configuration.md).

**WHAT IS NOT VERIFIED — do not treat the backend as working yet.** Everything above is plumbing
tested against a *stub* upstream. Nothing has talked to a real `swiftlet-server`, because that needs
the Swift toolchain build plus an 18–42 GB qpack download. Specifically unverified: (a) that a real
Qwen3.6/Qwen3-Next emits `<tool_call>` reliably when the tools block arrives as *system text* rather
than through its native template — this is the fidelity gap and the likeliest failure; (b) the exact
`swiftlet-server` stderr log format `peak_prompt_tokens` parses; (c) whether the shim's max-tokens
default is enough for an agent turn; (d) end-to-end tok/s on this box. **Per CLAUDE.md this is a
set-but-unverified parameter set — run the staged probe below before any grid.**

**Discovered while building, and it changes the cache story:** `Sources/SwiftletServer/main.swift`
constructs a **`QwenCPUModel`** with `retainAllLayers = true` — the *CPU* path. The Metal expert
cache (`QwenMetalModel(modelDir:cacheBudgetGB:)`) and `--cache-gb` exist **only on the `swiftlet` CLI's
`--gpu` path**, not the server. So the cache sweep described below cannot be run through the OpenAI
endpoint until the server is taught to use the Metal model — a small upstream change, and the second
thing to fix after tool calls. retort emits `--cache-gb` already so it works the moment it lands.

**ORIGINAL BLOCKER (what the shim exists to work around).** `Sources/SwiftletServer/main.swift`
is 210 lines: it exposes OpenAI chat-completions on loopback, never parses a `tools` array, and only
ever emits `finish_reason: "stop"` — there is no `tool_calls` path at all. Hermes drives its agentic
loop on OpenAI-format `tool_calls` (that is exactly what we verified oMLX emits for the 80B), so a
retort cell on Swiftlet **as it ships today would produce no code and score a false zero**,
indistinguishable from an incapable model — the failure mode CLAUDE.md's "suspect the harness before
the model" rule exists for. Worse than first assessed: `Message.content` is a non-optional `String`,
so the `{"role": "assistant", "content": null, "tool_calls": […]}` turn Hermes replays after every
tool call does not merely lose information, it **fails to decode and 400s the whole request**. The
shim normalises that too.

**Speed — the reason to be sceptical, quantified.** Swiftlet's own README claims **7–11 tok/s (35B)**
and **4.5–5 tok/s (80B)** on "an M5 Mac". This box is an **M5 Pro / 64 GB**, so those are directly
comparable numbers rather than an extrapolation. Against retort's *measured* oMLX throughput —
**~54 tok/s (35B, exp-25/26)** and **~61 tok/s (80B, exp-24)** — that is **5–8× slower on the 35B and
~12× slower on the 80B**. exp-25/26 established these runs are **generation-bound**, and that at
54 tok/s the timeout had to go 30 → 60 min before Go converted from all-zeros to 0.92 req_cov. Scale
that: **~5–8 h/cell for the 35B and ~6–13 h/cell for the 80B**, before replicates. At n=3 across a
few languages, on a machine that runs one experiment at a time, a Swiftlet grid is days-to-weeks.
**Do not put Swiftlet on the critical path for any headline result.** (Note the README says the
decode loop is *dispatch* bound, not IO bound — so the gap is an optimization gap, not a fundamental
SSD limit. Worth re-timing later rather than dismissing permanently.)

**Why it is still worth a probe — RAM stops being the constraint on model SIZE.** That, not faster
35B/80B inference, is the prize:
1. It would un-exclude the models recorded as too large just above — **Hy3 (295B-A21B)** and
   **Inkling-Small (276B-A12B)** — which are otherwise unreachable here at *any* speed. Swiftlet's
   own `assets/model-configs/` already ships a **`qwen3.5-397b.json`**, i.e. the approach targets
   models ~6× larger than this box fits.
2. It frees ~60 GB for a **large draft model**, feeding §3's speculative-decoding/MTP lever — the
   top speed lever, and the one that could pay back Swiftlet's own slowness.
3. `assets/model-configs/qwen3-next-80b-mlx4bit.json` shows the repacker accepts **MLX 4-bit input**,
   so it can repack the exact `mlx-community--Qwen3-Coder-Next-4bit` weights already on disk — a
   genuinely matched-weights backend comparison with only the serving layer varying.

**CORRECTION (2026-08-03, user) — 2.6/4.3 GB is the iPhone floor, not the design point, and the
cache size is the interesting factor.** `SwiftletCLI` takes **`--cache-gb`, defaulting to 8**, and
`ExpertCache.init(budgetBytes:)` sizes slots as `min(max(budget/stride, 16), total)` — capped at the
*whole model*, so at a large enough budget the expert cache holds everything and **streaming stops
happening at all**. Against 18 GB (35B) / 42 GB (80B) of qpack on disk that means: 24 GB M4 → ~12–14
GB cache (35B ~75% resident); **32 GB M1 Max → ~20–22 GB, the entire 35B resident**; 64 GB M5 Pro →
the entire 80B resident. So the published 7–11 / 4.5–5 tok/s are numbers at *some small cache*, not
a ceiling, and the speed claim above should be treated as unmeasured at our configuration.

**The measurement this makes cheap — and it is already instrumented.** `swiftlet` prints
`expert cache: N slots (X GB), H hits / M misses (P% hit rate)` after every run. So sweep
`--cache-gb` and watch whether tok/s tracks hit rate: if throughput stays flat as hit rate → 100%,
decode is **dispatch-bound** (as Swiftlet's own README claims) and no amount of RAM rescues it — the
fix would be batching expert matmuls, not caching. If throughput scales with hit rate, it was
IO-bound and the big-cache configuration is simply the right way to run it. **This is a textbook
`cache_gb` inference-lever factor with hit rate as a mediator response** — it belongs in §3
alongside quant level, and it is a ~10-minute smoke test, not an experiment. Note the README's
dispatch-bound claim predicts the pessimistic outcome; test it anyway, the counters are free.

**Sampling defaults differ from ours — record them.** `SwiftletSession` hardcodes temperature 0.7 /
top-p 0.8 for quantized non-thinking chat, and *bans EOS until a minimum length* (a guard against
quantized models stopping after 1–2 tokens). There is a `--greedy` flag. Per CLAUDE.md this is
exactly the set-but-unverified footgun that cost us the temp-1.0 result — pin and verify sampling
before comparing any Swiftlet number to an oMLX one.

**Tool calling is a smaller fix than it first looked.** `SwiftletSession` already calls
`tokenizer.applyChatTemplate(messages:)` — the model's real Jinja template — and already handles the
Qwen3.6-thinking vs Qwen3-Next-Instruct template split and `<think>` suppression. Qwen's own template
takes a `tools` argument and makes the model emit `<tool_call>{"name":…,"arguments":…}</tool_call>`.
So the work is: pass `tools` through to the template, parse those tags out of the generated text, and
emit OpenAI `tool_calls` with `finish_reason: "tool_calls"` instead of `"stop"`. That is the one
change that unlocks Swiftlet for Hermes.

**Verify before trusting a comparison:** the published qpack is named `Qwen3-Next-80B-A3B-qpack`. If
that is the *non-Coder* Qwen3-Next-80B, benchmarking it against our Qwen3-Coder-Next-80B numbers
confounds serving backend with model. **Repack our own weights rather than downloading theirs.**

**Staged probe (~1 h, do not skip to a grid) — the backend is built, so this is now a verification
sequence, in order:**
1. Build the Swiftlet checkout; fetch or repack a 35B qpack (repack *our* MLX 4-bit weights, per the
   confound above, rather than downloading theirs).
2. `swiftlet-server` up, then `retort`'s shim in front of it: POST a chat-completion **carrying a
   `tools` array** and confirm a real `<tool_call>` comes back and the shim converts it. This is the
   one that decides whether the whole backend is viable — the tools block reaches the model as system
   text, not through its native template.
3. Check the stderr log lines actually match `_SWIFTLET_PROMPT_RE`, else `peak_prompt_tokens` returns
   None and the context telemetry silently goes blank.
4. One full agentic cell on the CRUD task at a generous timeout, then `retort diagnose` on the result
   — confirm any zero is GENUINE, not TOOLING.
5. Only then the `cache_gb` sweep — and only after the server is switched to `QwenMetalModel`, since
   on the stock CPU-path binary the flag does nothing.

Steps 2–5 produce wall-clock numbers, so per CLAUDE.md they need the machine to themselves.

**Serving backends:** retort now supports **`serving.backend: omlx | llamacpp`** (2026-07-21). The
llama.cpp path (`llama-server`, Metal-native, GGUF, `--jinja` tool templates) serves models oMLX
can't — any GGUF whose arch + tool format are in *mainline* llama.cpp. It unblocks **Devstral**
(Mistral arch/parser are mainline) but NOT Laguna (arch unmerged). To add vLLM later (broadest
tool-parser incl. `poolside_v1`), extend `make_stack_manager` with a third backend — note vLLM's
Metal support is weak, so it suits a CUDA box, not this Mac.

---

## Standing method notes

- **If deleting caches frees NOTHING, check for an APFS local snapshot before deleting more**
  (2026-09-02, while running exp-64). Symptom: the volume sat at 15 GB free of 926 GB; ~110 GB of
  genuinely stale caches were deleted (prefix caches for completed exp-39/41/43/45/49, a July-vintage
  `~/.cache/omlx-ssd`) and `df` moved by 15 GB, then by **zero**. Cause: a
  `com.apple.TimeMachine.<date>.local` snapshot pins every freed block, so deletion is invisible
  until the snapshot is thinned. `tmutil listlocalsnapshots /` shows them;
  `tmutil thinlocalsnapshots / <bytes> 4` releases them — it drops only the LOCAL snapshot, not the
  backups on the Time Machine destination. Do not respond to "deleting freed nothing" by deleting
  more; check the snapshot first.
- **Model weights are disposable; results are not.** Pruning the HF cache of non-featured models
  (Devstral 4-bit + GGUF, gpt-oss-20b, the Qwen3-Coder-30B GGUF duplicate of a model we serve from
  MLX) freed 57 GB with zero loss: every run those models produced is already in `master.db`, and the
  weights redownload. Check `KNOWN_NONFEATURED` in `reporting/optimal.py` and the last `finished_at`
  in master.db before removing any; keep whatever a current `stacks.yaml` names.
- **`max_context_window: 32768` in oMLX settings is NOT the effective context — do not "fix" it**
  (checked 2026-09-01 while launching exp-64). Every local provenance shows the agent at
  `ctx=262144` beside a serving-layer `sampling.max_context_window: 32768`, which reads exactly like
  the silent-context-halving bug of the exp-35 era. It is not. Three pieces of evidence: the server's
  own `/v1/models` advertises `max_model_len: 262144` for these models; the value is identical in
  exp-49 and exp-62 provenance, so every historical local result was obtained under it; and exp-38's
  TypeScript unlock moved `context_threshold` 0.35 -> 0.9, i.e. the compaction point from ~92K to
  ~236K — **both far above 32K** — so that change could not have had any effect if 32K were the real
  window. It demonstrably did. `max_context_window` is a sampling default that the per-model
  `context_length` overrides; treat it as noise in the provenance, not as a cap.
- **n=3 per arm is a SCREENING size, not an evidence size** (exp-63, 2026-09-01). A two-arm
  comparison with n=3 vs n=3 has only C(6,3)=20 permutations, so the smallest two-sided permutation
  p it can return is 2/20 = **0.10** — α=0.05 is unreachable no matter how large the effect. exp-63
  proved this concretely: `maintainability` separated *perfectly* (every none run below every
  graphify run) and still scored p=0.100. **To assert a difference, use n≥5 per arm** — C(10,5)=252
  gives a floor of 0.008, which clears even a 6-metric Bonferroni threshold. n=3 results can rule an
  effect *in* as worth pursuing; they can never rule one *out*, and never establish one.
- **Price a cloud experiment from a COMPLETED cell, never an aborted one** (exp-63). A cell that
  failed early was used to project ~$1.47/cell; the real figure was ~$6.50/cell, 4.4x higher, on a
  run that totalled $40.
- **Incremental design:** add ONE new model/factor at a time; run only the new cells; compare
  against `master.db`. Never re-run existing baselines.
- **Spec-gate always ON.** Clean archive bloat (truncate `_agent_stdout.log`, strip
  node_modules/target) before committing.
- **Self-repair second-chance is the universal default** (every task, every run) — don't opt out
  with `--no-second-chance` unless asked. It repairs *completed-but-failed* runs; *crashes*
  (wall-timeouts) don't get it, so raise the timeout to convert crashes into repairable runs.
- **Timeout is per-experiment and LOCAL runs need more time** (local models are slow). Set
  `playpen.timeout_minutes` generously (~60 min local vs ~30 cloud). It's a property of the stack,
  not the task.
- **After each experiment:** `retort recover` + `retort aggregate`, update the blogs, move the
  write-up to [`past-experiments.md`](past-experiments.md), push.
- **Suspect the harness before the model:** a model that produces *no code* looks identical to a
  blocked file-write tool. Run `retort diagnose` on any surprising zero; `retort recover` cleans up
  the scorer TOOLING false-failures after every local run.
