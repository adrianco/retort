# The Optimal Stack

*Living document — last updated 2026-12-25 (first published 2026-07-14). This records **what to run today**: the leading stacks, and the exact configuration each one needs. It is not a history. Superseded stacks and rejected configurations are not discussed here; they are retired, and retirement is the point.*

---

> **Restated 2026-10-19 — a second-chance pass now counts half.** The metric is the probability a single *unattended* run is completely correct, and `aggregate` has always defined a pass that needed the self-repair second attempt as **half credit**. This page's generator counted it as a full pass, so every cell holding one overstated reliability (issue #53, fixed). The tables below are regenerated under the documented rule. The headline casualty: **the Qwen 80B's TypeScript cell is 0.83, not 1.00** (3 passes in 3 runs, one only on the second attempt), so no local stack now clears TypeScript unattended. Opus 5, Terra and GPT-5.6 Luna also dip by a point or two, and Terra's hard-task figure drops to 0.55.

> **Added 2026-12-25 (exp-122, exp-124) — a free model now does most of the staged plausibility build.** With Muse Glimmer 1.5 as the local rung of `retort metaharness develop` on the v0.1.0 docs, Muse met the Go stage (4/4, 118 min) and the Lean stage (1/1, 123 min) first time at \$0, and got 20 of the 22 Rust requirements in 99 minutes. Haiku 5.5 `low`, repairing Muse's Rust from the judge's two findings, finished it in 7 minutes for **\$0.28**. That is the whole cloud bill for all three stages, against \$2.74 in exp-114. The price is time: about 5.7 hours of local work against exp-114's 36 cloud minutes. This replaces the 2026-12-19 advice to keep the free rung off large stages: Muse handed parts of the job to sub-agents and never needed more than 125K of context. exp-122's own Rust stage is not counted, because the laptop was asleep with its lid closed while it ran (see [harness](harness-blog.md)). One climb each, stage-scoped. See [metaharness](metaharness-blog.md#update-2026-12-25-a-free-model-does-most-of-the-build).

> **Added 2026-12-23 (exp-120, exp-121, exp-123) — Muse passes the hard task 16 times in 16, in eight languages; Opus and Sonnet 5.6 measured, not featured.** Muse Glimmer 1.5 now has three hard-task runs each in python, go, typescript and rust, all first-try passes, plus one each in java, csharp, clojure and swift (clojure on the second attempt after the judge caught a head-to-head bug), every run inside an hour at \$0. The free hard-task routes for rust, typescript, java, csharp and swift are now Muse. Python and go stay on Qwen4 because the two tie on cost, pass rate and n, and the router breaks ties by stack order, not speed (Muse is faster: 48 against 62–84 min). Opus 5.6 and Sonnet 5.6 passed all 32 routine runs, but their effort dial barely changes cost: at `low` each costs about twice its 5.5 predecessor, at `xhigh` less. The 5.5s at `low` remain the cheaper operating points, so no recommendation changes.

> **Added 2026-12-23 (exp-119) — Muse passes the hard task in Rust, the first free model to do it** (48 min, \$0, first try, n=1). No local stack had attempted brazil in Rust before, so the free route there is new: the unbudgeted router now sends hard Rust to Muse instead of Haiku 5.5 `low`. With `--min-n 2` it stays on Haiku until a second run. Before the re-run the Hermes context engine was upgraded so that a flood of large tool results can be compacted (see harness). This run never reached the threshold, so the fix was not exercised.

> **Added 2026-12-21 (exp-118) — Muse on the hard task: 6/6 over two runs in python, go and typescript** (30–58 min, \$0), now the free candidate there with n=2. Its Rust attempt crashed on a harness fault (Hermes' post-edit `rustfmt --check` returned the whole-file diff after every patch until the 262K context overflowed) and is excluded. A network watch during the run found no outbound connection from llama-server or Hermes; only the agent's package installs reached the internet.

> **Added 2026-12-21 — Muse Glimmer 1.5: second runs pass, medium effort is no faster.** A second run on Erlang, C, Clojure, Swift and Elixir passed 5/5 on Hermes v1.0.8 (exp-117), so Muse is 18/18 on the routine task; each second run was 10–55% slower than the first. With those runs its Erlang mean is 34.9 minutes, over a 30-minute budget, so a time-budgeted route still sends Erlang to Haiku. At `reasoning_effort` medium (served under its own id, not pooled) it passed 13/13, one on a retry, in 202 minutes against 209 at the default: keep the default.

> **Added 2026-12-20 — Muse Glimmer 1.5 30B joins as a second free local stack; GPT-6.3 Astra measured, not featured.** Muse Glimmer 1.5 (Meta's dense 30B, first-party INT4 Q4_K GGUF) on llama.cpp 1.2.0 + Hermes v0.23.0 passed **13/13 routine and 3/3 hard (python, go, typescript)** at one run per cell, every run on the first attempt and inside the 60-minute wall (exp-116). Configuration: the model card's sampling (temperature 1.0, top_p 0.95, top_k 64, min_p 0, no repetition penalty), `reasoning_effort` left at the template default (xhigh), context 262144 with `lcm` at `context_threshold` 0.9. Peak context stayed under 96K and it never compacted. It is the free route for **rust**, where Qwen4 has a crash in three runs; elsewhere Qwen4 keeps the \$0 routes, because at equal cost the router prefers the better-replicated cell. Pick Muse over Qwen4 when the language is a niche one and a one-hour wall matters: it took 10–30 minutes where Qwen4 took 38–77. **GPT-6.3 Astra** at `low` (exp-115) passed 12/13 on each task at 9–13% less than 6.2 Astra. It misses C# on both, and is not the cheapest 1.00 anywhere.

> **Added 2026-12-19 — on the v0.1.0 plausibility docs, Haiku 5.5 built every stage (exp-114).** The first run of the release task (21 ADRs, 43 requirements) used `retort metaharness develop` with feedback and repair on. It met all three stages for **\$2.74 in 6 attempts**, and never needed Sonnet or Opus. Rust (R1–R22 + R36) was **Haiku 5.5 `low`, then Haiku 5.5 `medium` repairing it, \$1.80**. Go (R23–R25) was **Haiku 5.5 `low`, \$0.29**, and Lean (R34) **Haiku 5.5 `low`, \$0.64**. They are in `optimal.json` under plausibility-from-docs, marked with `scope` and `source`. One climb each, stage-scoped, not whole-task passes. For a staged build from design docs, **start at Haiku 5.5 with repair on, and keep the free local rung off large stages**: Qwen4-35B hit the 90-minute wall twice while still generating, which cost three of the four and a half hours. (Superseded 2026-12-25: with Muse as the local rung, start local and let Haiku repair. See the note above.) See [metaharness](metaharness-blog.md#update-2026-12-19-the-v010-docs-built-for-274).
>
> **Updated 2026-12-15 — on a new codebase with no history, start a ramp at Haiku 5.5. If the design names RuvNet libraries, give the agent the ruvnet-brain MCP (`tooling: ruvnet-brain`).** `retort metaharness ramp` runs the cheapest stack first and escalates only what fails. On the new design-docs task (35 requirements, Rust and Go), exp-107 gave Haiku 5.5 and Opus 5.5 at `low` 34/35 each, for \$1.57 and \$7.83. Both missed the one requirement to link ruVector at a pinned commit. exp-108 re-ran the ladder with the brain, and both then depended on the real library and met that requirement. Opus again reached 34/35 (\$9.31), this time short on the Lean model. Haiku fell to 30/35. Nothing fully passed. With one run per stack, Haiku's drop cannot be told from noise, so Haiku stays the first rung. The recommendations below are unchanged: the routes above come from the routine and hard benchmarks. See [tasks](tasks-blog.md).
>
> **Added 2026-12-16 — stage routes learned by `retort metaharness develop` (exp-109).** (These are on the pre-release plausibility docs, task `plausibility-prerelease` since 2026-12-17. The v0.1.0 routes are in the note above.) Building the same task in stages, metaharness met Rust (R1–R22) on Opus 5.5 `low` and the Lean model (R34) on **Haiku 5.5 `low` for \$0.62**. Go (R23–R25) first needed Opus 5.5 `medium` (\$4.52). With the judge's findings fed to the next attempt (exp-110), it is **Haiku 5.5 `low`, then Haiku 5.5 `medium` repairing it, for \$0.47**. These three are in `optimal.json` under plausibility-prerelease, each marked with a `scope` (the requirements the stage covered) and a `source`. They are one climb each and not whole-task passes, so treat them as starting rungs for a similar staged build, not as recommendations. See [metaharness](metaharness-blog.md#update-2026-12-16-metaharness-drives-a-development-task-and-learns-lean).

> **Updated 2026-12-06 — a free local model now clears every routine language and the hard task.** Qwen4-35B-A3B on llama.cpp, served on a 64 GB Mac, passed **all 13 routine languages** on the first attempt (exp-100). Deepened, typescript, csharp, cpp and objc are 4/4 and rust is 2/3. On the **hard task** it passed python, go and typescript, the first local passes there ever. It is featured as a \$0 local stack, and it is slow: 4–14 minutes on the common languages, 30–80 on the niche ones. Two traps came with it. On **oMLX 0.8.5** the same model looped (every failure was a repetition loop, and the incumbent 35B looped too), so the serving layer stays on 0.5.0rc1. And it wants its vendor's **temperature 1.0**, which the old "never 1.0" rule would have forbidden. Fed back into `optimal.json`, it gave the metaharness router a \$0 route in 12 of 13 routine languages: the routed routine benchmark (exp-101) passed **13/13 for \$0.02**, down from \$0.72, in **6 hours instead of 67 minutes**. On the hard task the same loop trusted three one-run local passes, and one of them timed out at 150 minutes (12/13). See [Configuration](#local-qwen4-35b-a3b-on-llamacpp--the-first-local-stack-to-clear-every-language).

> **Updated 2026-12-04 — metaharness can now pick the stack for you, and it beats every fixed stack that passes everywhere.** ruvnet's `@metaharness/router`, trained only on [`optimal.json`](optimal.json), routed each of the 13 languages to the cheapest stack measured to pass: a \$0 local Hermes model where one qualifies, otherwise a cloud model at a measured thinking level (exp-99, one run per language per task). **It passed 26/26: 13/13 routine for \$0.72 and 13/13 hard for \$4.83.** The cheapest single fixed stack that also passes all 13 is Opus 5.5 at `low`, at \$6.26 and \$29.66, so routing costs **1/9 and 1/6** of that. Haiku 5.5 at `low` is cheaper still (\$0.33 and \$4.30) but misses one language per task. Most of the routine bill is one outlier: csharp, which no cheap stack clears, cost \$0.49 of the \$0.72. **Leave csharp out and the routed stack is the cheapest stack that passes all 12 remaining languages: \$0.23, against \$0.31 for Haiku 5.5 and \$5.87 for Opus 5.5.** See [Or let metaharness route it](#or-let-metaharness-route-it).

> **Updated 2026-11-22 — GPT-6.2 Sol joins at `low` for two hard-task cells; GPT-6.2 Astra is the fastest hard-task stack but not yet featured.** Both ran through Codex at `low` on all thirteen languages and both tasks (exp-98; one run per cell). **Sol** (\$2/\$10) passed 13/13 routine at \$0.13 and 12/13 hard at \$0.49. On routine work it costs more than Haiku 5.5 and Terra 6.1. On the hard task, though, it is now the cheapest stack at 1.00 in **c** (\$0.52, against Opus 5.5's \$3.00, because Haiku 5.5 is 0.67 there) and **elixir** (\$0.47, against Haiku's \$0.71). It is featured for those two cells, on the same one-run footing as GPT-6.1 Terra's routine c. **Astra** (\$8/\$40) passed 13/13 routine at \$0.34 and 12/13 hard at \$0.83 and **255 s a run**. That is the fastest hard-task mean of any stack measured at ≥0.9 across all thirteen languages (Opus 5.5 at `low` averages 448 s and Haiku 5.5 472 s). On all sixteen cells it shares with isolated Opus 5.5 `low` runs, Astra was both faster and cheaper: **1.1–4.1× faster and 1.3–5.2× cheaper**. The range is wide because the two Opus baselines differ: the gap is large against exp-79 and narrow against exp-83's three languages. Both models missed only C# on the hard task, and for the same reason: they wrote hand-rolled tests with no test framework, so `dotnet test` found nothing to measure (#74). That one miss keeps Astra below Opus 5.5's 1.00, and Sol or Haiku 5.5 is cheaper in every hard cell. Astra is the speed pick to watch.

> **Updated 2026-11-14 — Fable 5.2 measured on both tasks, not featured.** Fable 5.2 at `low` passed all thirteen languages on both tasks, every run on the first attempt (exp-94/95 routine, exp-97 hard; n=1 per cell). On the hard task it cost \$4.10–6.88 a run, about half of Fable 5 (which ran at default effort), but **1.3–2.7× Opus 5.5** on every matched cell for the same 1.00 (against the isolated exp-79 runs; 2.0–4.7× against exp-75). Opus 5.5 clears every hard cell more cheaply, and Haiku 5.5 and the GPT Terras clear the routine cells for less, so nothing below changes.

> **Updated 2026-11-08 — GPT-6.1 Terra joins at `low`, and a C# scorer bug is fixed.** GPT-6.1 Terra via Codex at `low` passed all thirteen routine languages (exp-92/93) at about \$0.04–0.06 a run. It is now the cheapest qualifying stack for **c** and **objc**. Separately, the C# coverage scorer had been running the *app* project instead of the tests whenever the app's `.csproj` sat at the root (#65). That turned passing suites into "tests did not run". Rescoring recovered Haiku 5.5's one routine csharp miss as a second-attempt pass, so Haiku's csharp cell is **0.83**, up from 0.67.

## What this document is

A **stack** is the whole thing you actually deploy, not just a model:

> **language × model × quantization × serving layer × agent × context engine × sampling × prompt**

Retort scores stacks on **pass-proportion** — run a stack N times on a real task and count the fraction whose output *fully implements the spec*: every requirement on a fixed checklist, tests that actually execute, verified by an independent evaluator. A run that misses one requirement is a failure, not a 0.9. Read it as *the probability that a single unattended run comes out completely correct.*

That harsh bar is deliberate, because it is the number that decides whether you can let a stack work unattended.

## Lifecycle: how a stack gets here, and how it leaves

This document is the human-readable view of a lifecycle the tool already runs. Each stage is a retort command, so entries here are *derived*, not curated by taste:

```
CANDIDATE ──► SCREENING ──► TRIAL ──► PRODUCTION ──► RETIRED
```

| Stage | What it means | How it's decided |
|---|---|---|
| **Candidate** | a new model, agent or configuration appears | `retort intake --factor model --level <new>` augments the existing design rather than restarting it |
| **Screening** | Resolution III — do its main effects matter at all? | `retort run --phase screening` → `retort analyze` |
| **Trial** | Resolution IV/V — interactions estimated | `retort promote --from screening --to trial` (gate: p-value) |
| **Production** | **listed in this document** — the recommended stack for its niche | `retort promote --to production` (gate: posterior confidence); `retort maturity` scores readiness |
| **Retired** | dominated on *every* metric by a newer stack — removed, not demoted | `retort report pareto` identifies who is still non-dominated |

The gates are configuration, not opinion — they live in each `workspace.yaml`:

```yaml
promotion:
  screening_to_trial:   { p_value: 0.10 }
  trial_to_production:  { posterior_confidence: 0.80 }
```

**A stack earns a place here only by leading on an axis a developer actually chooses along** — a language, a task size, a cost or latency budget. Being new is not a qualification. When it leads on none, `retort report pareto` shows it dominated and it comes out. The list stays short on purpose.

Configurations that reliably degrade a stack are eliminated outright and recorded as **forbidden settings** (below). New model releases — frontier and local — trigger a re-qualification pass, so this document is expected to churn.

---

## Start here: the cheapest (model × thinking level) that clears each cell

**A stack is a model *and* a thinking level, and the dial costs far more than the model choice does.** The cleanest measurement is Opus 5.5's full ladder (exp-74, six levels × two languages, n=3 a cell): **every one of the 36 runs scored 1.00, and the bill spanned 27× — \$0.38 at `low` against \$10.26 at `max`, with wall-clock spanning 58×.** Identical output, 27× the money. An earlier sweep across four Claude versions on one cell found the same shape at 16×, so this is a property of the dial rather than of one release. **Turning the dial up buys nothing the gate can see; it is the single most expensive mistake available in this document.** So the recommendation is always a pair, never a model alone.

The machine-readable form of the table below is committed at **[`optimal.json`](optimal.json)** (regenerate with `retort report optimal --routing-json optimal.json`) so other tools — the metaharness router, CI, your own scripts — can consume the routing decision directly rather than scraping prose.

<!-- GEN:per-language-routing START -->
| Language | Routine → cloud | pass | $ | Routine → local | Hard → cloud | pass | $ |
|---|---|---:|---:|---|---|---:|---:|
| **c** | GPT-6.1 Terra (codex, low) @ `low` <sub>n=2</sub> | 1.00 | $0.04 | Qwen4-35B-A3B + MTP (local llama.cpp, $0) @ `default` <sub>n=3</sub> | GPT-6.2 Sol (codex, low) @ `low` <sub>n=4</sub> | 1.00 | $0.50 |
| **clojure** | Haiku 5.5 @ `low` <sub>n=5</sub> | 1.00 | $0.01 | Qwen4-35B-A3B + MTP (local llama.cpp, $0) @ `default` <sub>n=3</sub> | Haiku 5.5 @ `low` <sub>n=6</sub> | 1.00 | $0.38 |
| **cpp** | Haiku 5.5 @ `low` <sub>n=4</sub> | 1.00 | $0.03 | Qwen4-35B-A3B (local llama.cpp, $0) @ `default` <sub>n=6</sub> | Haiku 5.5 @ `low` <sub>n=6</sub> | 1.00 | $0.44 |
| **csharp** | GPT-5.6 Terra @ `default` <sub>n=2</sub> | 1.00 | $0.37 | Qwen4-35B-A3B (local llama.cpp, $0) @ `default` <sub>n=6</sub> | Haiku 5.5 @ `low` <sub>n=6</sub> | 1.00 | $0.30 |
| **elixir** | Haiku 5.5 @ `low` <sub>n=5</sub> | 1.00 | $0.02 | Qwen4-35B-A3B + MTP (local llama.cpp, $0) @ `default` <sub>n=3</sub> | GPT-6.2 Sol (codex, low) @ `low` <sub>n=3</sub> | 1.00 | $0.47 |
| **erlang** | Haiku 5.5 @ `low` <sub>n=6</sub> | 1.00 | $0.04 | Qwen4-35B-A3B (local llama.cpp, $0) @ `default` <sub>n=2</sub> | GPT-6.2 Sol (codex, low) @ `low` <sub>n=2</sub> | 1.00 | $0.49 |
| **go** | Haiku 5.5 @ `low` <sub>n=6</sub> | 1.00 | $0.01 | Qwen3-Coder-Next 80B @ `default` <sub>n=3</sub> | GPT-5.6 Terra @ `low` <sub>n=2</sub> | 1.00 | $0.40 |
| **java** | Haiku 5.5 @ `low` <sub>n=5</sub> | 1.00 | $0.02 | ThinkingCap-Qwen3.8-27B DWQ (local, $0, 21 GB) @ `default` <sub>n=5</sub> | Haiku 5.5 @ `low` <sub>n=6</sub> | 1.00 | $0.34 |
| **objc** | Haiku 5.5 @ `low` <sub>n=3</sub> | 1.00 | $0.04 | Qwen4-35B-A3B (local llama.cpp, $0) @ `default` <sub>n=6</sub> | Haiku 5.5 @ `low` <sub>n=6</sub> | 1.00 | $0.37 |
| **python** | Haiku 5.5 @ `low` <sub>n=6</sub> | 1.00 | $0.01 | Qwen3-Coder-Next 80B @ `default` <sub>n=3</sub> | Haiku 5.5 @ `low` <sub>n=4</sub> | 1.00 | $0.21 |
| **rust** | Haiku 5.5 @ `low` <sub>n=7</sub> | 1.00 | $0.02 | Muse Glimmer 1.5 30B (local llama.cpp, $0) @ `default` <sub>n=1</sub> | Haiku 5.5 @ `low` <sub>n=6</sub> | 1.00 | $0.24 |
| **swift** | Haiku 5.5 @ `low` <sub>n=5</sub> | 1.00 | $0.02 | Qwen4-35B-A3B + MTP (local llama.cpp, $0) @ `default` <sub>n=3</sub> | Haiku 5.5 @ `low` <sub>n=6</sub> | 1.00 | $0.27 |
| **typescript** | Haiku 5.5 @ `low` <sub>n=4</sub> | 1.00 | $0.01 | Qwen4-35B-A3B (local llama.cpp, $0) @ `default` <sub>n=6</sub> | Haiku 5.5 @ `low` <sub>n=4</sub> | 1.00 | $0.13 |
<!-- GEN:per-language-routing END -->

> **Reading the `effort` column — it is the level to actually pass.** Each cell names the thinking level the winning runs used: `default` means they passed no `--effort` flag, and a named level means they used it. A cell measured at exactly one level used to be flattened to `default`, which told you to pass no flag when the runs behind the number had used, say, `low` — Opus 5.5's hard-task cells were mislabelled that way until 2026-09-24. Where a stack has been swept across levels, each level competes separately and the cheapest qualifying one wins; where it has not, a single level means *"this is what was measured"*, not *"this was compared and won"*.
>
> **The dial has now been swept six times, and the answer has not changed once:** exp-49 (four Claude versions, one cell), exp-55 (Terra and Opus 5, five levels, python and go), exp-65 (Fable 5.1, four languages), exp-74 (Opus 5.5, six levels), exp-77 (Sonnet 5.5, six levels) and exp-84 (Haiku 5.5, six levels — all 36 runs 1.00, `max` 25–36× the cost of `low`). Every sweep found the top of the dial buying nothing measurable and costing multiples. **Default to `low` on any model whose `low` clears your cell.**
>
> **A `null` means nothing measured clears the bar for that cell** — not "untested". And read the `n`: several cells are n=1, where a 1.00 is much weaker evidence than a 1.00 at n=9.
>
> ✅ **One bar for every stack: 1.00.** Local stacks used to qualify at **0.50**, on the view that a \$0 stack is worth a lower bar if you are watching it. That contradicted the metric's own definition — *the probability a single **unattended** run comes out completely correct*, where a single sub-1.0 run is a fail — and it let a coin flip outrank a perfect stack purely on price (python-on-hard-task recommended the local 35B at **0.50**). Being free is already expressed in the cost column; it should not also lower the standard.
>
> Raising local to 1.00 did **not** push local out of the recommendations — it picked a *better* local stack: routine python and go moved from the 35B (now measured at 0.72 / 0.75 over a much larger n) to the **80B at 1.00, still \$0**. The double standard had been hiding the more reliable free option. Hard-task python moved off the local 35B at 0.50 to a cloud stack at 1.00, which is the honest answer.

## Or let metaharness route it

The table above is a routing decision written out by hand. It can also be made by a router, and that is what exp-99 tested: **does a router trained on these measurements actually deliver them?**

**How it works.** [`retort-route`](packages/retort-route/) turns `optimal.json` into the training format of ruvnet's [`@metaharness/router`](https://www.npmjs.com/package/@metaharness/router), and the router (k-NN, cheapest candidate predicted to clear the bar) picks a stack for each language. The candidates are every (model, thinking level) that `optimal.json` routes to. Each language's measured pass-proportion is the label, and the mean cost per run is the price. Local stacks cost \$0, so they win every language they clear. Nothing measured is hard-wired: regenerate `optimal.json` and the routes follow. A **local** `optimal.json` is used first if one exists, because it describes your own machine's local models and your own benchmarks. Then `retort run` executes the routed design like any other.

```bash
retort report optimal --routing-json optimal.json      # refresh the feed
retort metaharness route --task rest-api-crud --out experiments/<you>/experiment-NN/rest-api-crud
npx retort-route route --task rest-api-crud --language rust   # from any repo
```

**What it chose** (from `optimal.json` of 2026-12-04, before exp-99's runs were added):

- **Routine:** python and go to the local Qwen3-Coder-Next 80B and java to the local ThinkingCap 27B, all \$0. c and objc went to GPT-6.1 Terra at `low`, csharp to GPT-5.6 Terra at `default`, and the other seven languages to Haiku 5.5 at `low`.
- **Hard:** c and elixir went to GPT-6.2 Sol at `low`, go to GPT-5.6 Terra at `low`, and the other ten to Haiku 5.5 at `low`. No local stack clears the hard task in any language.

**Why two Terras.** GPT-5.6 Terra is superseded by GPT-6.1 Terra, yet the router sent it two cells. That is the measurements speaking, not a mistake. Routine csharp: 5.6 Terra passed 1/1, while 6.1 Terra scored 0.67 there (two of its three passes needed the second attempt, which counts half). Hard go: 5.6 Terra passed 1/1, and 6.1 Terra has never been run on the hard task. Removing it by hand would mean overriding the data the router exists to follow. The honest fix is to measure 6.1 Terra in those cells.

**What happened — all 26 runs passed on the first attempt:**

<!-- GEN:metaharness-cost START -->
**rest-api-crud (routine)** — one run in each of 13 languages

| stack | languages fully passed | mean pass | cost to run the benchmark | wall-clock (min) | runs behind it |
|---|---|---|---|---|---|
| **metaharness-routed, exp-101** | 13/13 | 1.00 | $0.02 | 361 | 13 |
| **metaharness-routed, exp-104** | 13/13 | 1.00 | $0.08 | 207 | 13 |
| gpt-6-luna @ low | 3/13 | 0.64 | $0.16 | 21 | 39 |
| **metaharness-routed, exp-102** | 13/13 | 1.00 | $0.25 | 131 | 13 |
| claude-haiku-5-5 @ low | 12/13 | 0.99 | $0.33 | 26 | 45 |
| **metaharness-routed, exp-99** | 13/13 | 1.00 | $0.72 | 67 | 13 |
| gpt-6.1-terra @ low | 11/13 | 0.94 | $0.76 | 30 | 23 |
| gpt-6.2-sol @ low | 12/13 | 0.96 | $1.90 | 35 | 13 |
| gpt-6.3-astra @ low | 12/13 | 0.92 | $3.90 | 24 | 13 |
| gpt-6.2-astra @ low | 12/13 | 0.96 | $4.47 | 23 | 13 |
| claude-opus-5-5 @ low | 13/13 | 1.00 | $6.21 | 22 | 80 |
| claude-fable-5-2 @ low | 13/13 | 1.00 | $12.17 | 23 | 13 |
| claude-fable-5 @ default | 13/13 | 1.00 | $28.53 | 52 | 24 |
| claude-opus-5 @ default | 12/13 | 0.96 | $40.05 (partly unpriced) | 136 | 16 |

**brazil-soccer-mcp (hard)** — one run in each of 13 languages

| stack | languages fully passed | mean pass | cost to run the benchmark | wall-clock (min) | runs behind it |
|---|---|---|---|---|---|
| **metaharness-routed, exp-105** | 12/13 | 0.92 | $4.23 | 356 | 13 |
| claude-haiku-5-5 @ low | 12/13 | 0.97 | $4.30 | 104 | 39 |
| **metaharness-routed, exp-101** | 12/13 | 0.92 | $4.50 | 371 | 13 |
| **metaharness-routed, exp-99** | 13/13 | 1.00 | $4.83 | 106 | 13 |
| gpt-6.2-sol @ low | 12/13 | 0.92 | $6.86 | 120 | 13 |
| gpt-5.6-terra @ low | 2/13 | 0.23 | $9.82 | 77 | 13 |
| gpt-6.3-astra @ low | 11/13 | 0.88 | $9.85 | 55 | 13 |
| gpt-6.2-astra @ low | 12/13 | 0.92 | $10.80 | 55 | 13 |
| claude-opus-5-5 @ low | 13/13 | 1.00 | $29.66 | 112 | 32 |
| claude-fable-5-2 @ low | 13/13 | 1.00 | $70.59 | 165 | 13 |
| claude-fable-5 @ default | 13/13 | 1.00 | $148.11 | 243 | 21 |
| claude-opus-5 @ default | 11/13 | 0.92 | $306.86 (partly unpriced) | 646 | 13 |

**rest-api-crud (routine), without csharp** — one run in each of 12 languages

| stack | languages fully passed | mean pass | cost to run the benchmark | wall-clock (min) | runs behind it |
|---|---|---|---|---|---|
| **metaharness-routed, exp-101** | 12/12 | 1.00 | $0.02 | 352 | 12 |
| **metaharness-routed, exp-104** | 12/12 | 1.00 | $0.08 | 159 | 12 |
| gpt-6-luna @ low | 3/12 | 0.64 | $0.14 | 18 | 36 |
| **metaharness-routed, exp-99** | 12/12 | 1.00 | $0.23 | 60 | 12 |
| **metaharness-routed, exp-102** | 12/12 | 1.00 | $0.25 | 117 | 12 |
| claude-haiku-5-5 @ low | 12/12 | 1.00 | $0.31 | 25 | 42 |
| gpt-6.1-terra @ low | 11/12 | 0.96 | $0.58 | 23 | 20 |
| gpt-6.2-sol @ low | 12/12 | 1.00 | $1.52 | 29 | 12 |
| gpt-6.3-astra @ low | 12/12 | 1.00 | $3.40 | 20 | 12 |
| gpt-6.2-astra @ low | 11/12 | 0.96 | $3.93 | 20 | 12 |
| claude-opus-5-5 @ low | 12/12 | 1.00 | $5.81 | 20 | 74 |
| claude-fable-5-2 @ low | 12/12 | 1.00 | $11.42 | 22 | 12 |
| claude-opus-4-8 @ default | 11/12 | 0.99 | $13.14 | 59 | 49 |
| claude-fable-5 @ default | 12/12 | 1.00 | $25.27 | 48 | 23 |
| claude-opus-5 @ default | 11/12 | 0.96 | $37.87 (partly unpriced) | 130 | 15 |

_Left out because csharp is the one routine language no cheap stack clears unattended (Haiku 5.5 `low` is 0.83 there), so the router sends it to a far dearer cloud stack, and that one cell dominates the routed total._

_Cost = sum over languages of the cell's mean USD/run (list price; local stacks $0). Fixed stacks are every frontier (cloud) model@effort measured in all languages of the task; routed runs are excluded from them. Generated by `retort report optimal --write`._
<!-- GEN:metaharness-cost END -->

**Reading it.** On both tasks the routed stack is the **only** entry that passes all 13 languages for less than Opus 5.5 at `low`. That is 1/9 of Opus 5.5's cost on routine work and 1/6 on the hard task, and 1/17 and 1/15 of Fable 5.2's. Every fixed stack that is cheaper misses at least one language. Haiku 5.5 at `low` misses routine csharp (0.83) and hard c (0.67), and the routed stack pays about \$0.40 and \$0.55 more to cover exactly those cells. That is the router's job, and it is a small premium. Against a "default" frontier choice (Opus or Fable for everything) it is a large saving.

**Without the csharp outlier, routing wins outright.** csharp is the one routine language no cheap stack clears unattended (Haiku 5.5 is 0.83 there). The router had to send it to GPT-5.6 Terra at `default`, which cost \$0.49, two thirds of the routed total. On the other 12 languages (third table) the routed stack cost **\$0.23 for 12/12**. That is the cheapest stack that passes every one of them: 25% below Haiku 5.5 at `low` (\$0.31), **1/25 of Opus 5.5** (\$5.87) and **1/49 of Fable 5.2** (\$11.42). The saving over Haiku is the three \$0 local cells, and so is the time: 60 minutes against Haiku's 25. The routed figure is one run per language. The comparators are means over more runs, so treat 25% as indicative, not precise.

**The second turn of the loop (exp-101, 2026-12-06).** Once Qwen4-35B-A3B's free local results were in the feed, the router sent 12 of the 13 routine languages to \$0 local models. Routine passed 13/13 for \$0.02 against turn 1's \$0.72, but took 361 minutes against 67. The hard task went 12/13: three cells went local on one-run evidence, and python ran into the 150-minute wall. The tables above carry both turns. The lesson for any cost-only router is that a \$0 route with one run behind it, on a slow and variable model, is not a sure thing. Weight by evidence, and budget for time.

**Budgeted routing (exp-102, 2026-12-07).** `retort-route` now has opt-in filters `--min-n` and `--max-minutes`, and `optimal.json` lists every qualifying candidate per cell. Routed with `--min-n 2 --max-minutes 30`, the routine benchmark went to 6 free local cells and 7 Haiku cells and passed **13/13 for \$0.25 in 131 minutes**. That is a third of turn 1's cost and a third of turn 2's time. **Recommended setting for routine work on a local box:** `min_n: 2, max_minutes: 30` in `config/metaharness.yaml` (`routing_agent`). Leave them unset if dollars are all that matter and time is free. **With Qwen4 + MTP in the feed (exp-104),** the same setting sent four more languages to \$0 and passed **13/13 for \$0.08 in 207 minutes**. Ten languages ran locally and three on Haiku 5.5 `low`. **On the hard task, don't route to local (exp-105, 2026-12-08).** With `--min-n 2 --max-minutes 90`, three hard languages went to Qwen4 and the run scored 12/13 for \$4.23 in 356 minutes. Fixed Haiku 5.5 `low` costs about the same (\$4.30, 12/13) in 104 minutes. Each free hard cell saves only about \$0.36 and costs an hour or more, with real variance. For hard work keep `max_minutes: 30`, which keeps every hard cell in the cloud, or use `--cloud-only`.

Four caveats, all visible in the data:

- **The router minimises dollars, not time.** The three \$0 local cells took 44 of the routine task's 67 minutes (go 11.6, python 4.3, java 27.7) where Haiku takes about two minutes each. If wall-clock matters, route with `--cloud-only`.
- **Training costs are point estimates.** Measured spend came in above the router's prediction: \$0.72 against \$0.49 routine, and \$4.83 against \$4.15 hard. Most of the gap is two cells. csharp on GPT-5.6 Terra cost \$0.49 against its one-run \$0.26, and the Haiku erlang hard run took 24.5 min and \$0.93 against a three-run mean of \$0.54. The routed row is itself one run per language.
- **The router takes one price per model**, its mean over the task. A model that is cheap on average can therefore beat one that is cheaper in a particular cell. The receipt lists any such cell, and none occurred here.
- **The loop closes.** exp-99's runs feed back into `optimal.json`, and two routes moved on the next regeneration. Routine objc went from GPT-6.1 Terra to Haiku 5.5, because Terra's new run was dearer. Hard erlang went to GPT-6.2 Sol at `low` on a single run, because Haiku's expensive erlang run raised its mean: that is the n=1 weakness the routing notes above warn about, now happening for real. The next routed run will act on both.

## The leading stacks

Reliability, cost and time are all reported **per task size** — routine and hard are different jobs, and a stack that is cheap-and-certain on routine work can be neither on a hard one. The **routine reliability here is a cross-language blend and is the least useful number in this document** — it hides a stack's weak languages inside its strong ones (local Qwen passes Python/Go but not Rust; Opus 4.8 dips on Java). Use it only as a rough sort; the [per-language success-rate matrix](#what-to-run-by-language-and-task-size) below is the number to actually decide on. (Hard reliability is single-task, measured on Python/Go.)

<!-- GEN:leading-stacks START -->
| Stack | Reliability (routine · hard) | Cost (routine · hard) | Time (routine · hard) |
|---|---:|---:|---:|
| **Qwen4-35B-A3B (local llama.cpp, $0)** | 0.97 · 0.75 | $0.00 · $0.00 | 1521 s · 4544 s |
| **Qwen4-35B-A3B + MTP (local llama.cpp, $0)** | 0.93 · 1.00 | $0.00 · $0.00 | 1751 s · 4398 s |
| **Muse Glimmer 1.5 30B (local llama.cpp, $0)** | 1.00 · 0.97 | $0.00 · $0.00 | 1114 s · 2780 s |
| **Claude Opus 5.5** | 1.00 · 1.00 | $0.99 · $2.57 | 206 s · 567 s |
| **Claude Haiku 5.5** | 0.99 · 0.98 | $0.05 · $0.36 | 157 s · 498 s |
| **Claude Opus 5** | 0.99 · 0.96 | $3.29 · $28.71 | 554 s · 2868 s |
| **Claude Fable 5** | 1.00 · 1.00 | $1.58 · $10.47 | 166 s · 1090 s |
| **GPT-5.6 Terra (codex)** | 0.98 · 0.56 | $0.25 · $1.39 | 178 s · 713 s |
| **GPT-6.1 Terra (codex, low)** | 0.94 · — | $0.07 · — | 160 s · — |
| **GPT-6.2 Sol (codex, low)** | 0.96 · 0.95 | $0.15 · $0.51 | 162 s · 548 s |
| **GPT-5.6 Luna (codex)** | 0.67 · 0.17 | $0.09 · $0.34 | 153 s · 371 s |
| **Claude Sonnet 5** | 1.00 · 0.93 | $1.10 · $7.64 | 237 s · 1252 s |
| **Claude Opus 4.8** | 0.98 · 0.59 | $0.93 · $3.27 | 258 s · 608 s |
| **Claude Opus 4.7** | 1.00 · 0.40 | $0.92 · $2.95 | 165 s · 500 s |
| **Qwen3.6-35B-A3B (local, $0)** | 0.74 · 0.25 | $0.00 · $0.00 | 383 s · 1542 s |
| **Qwen3-Coder-Next 80B (local, $0, ctx 0.9)** | 0.94 · 0.00 | $0.00 · $0.00 | 604 s · 2014 s |
| **ThinkingCap-Qwen3.8-27B DWQ (local, $0, 21 GB)** | 1.00 · 0.00 | $0.00 · $0.00 | 1773 s · 5403 s |
<!-- GEN:leading-stacks END -->

> ⚠️ **The cost and time columns pool whatever effort levels each stack was measured at, and those differ between stacks — so do not read them against each other as like-for-like.** Opus 5's `$28.71` hard figure averages its entire exp-55 effort ladder including `max` cells that cost \$85; Opus 5.5's `$2.57` pools exp-75's `low` runs with exp-83's `low` and `high` neutral-prompt runs and with exp-79's isolated re-run, which ran on Claude Code 2.1.284 and wrote 59–77% more output for the same work (a CLI-release or day effect, not isolation — exp-83's later isolated runs match exp-75). Compared properly — same task, same language, same `low` effort — Opus 5.5 is **3.5–5.8×** cheaper than Opus 5 on the hard task (python \$1.40 vs \$8.14, go \$1.99 vs \$7.03), not 13.8×. The same distortion inflates Opus 5.5's own routine figure to \$1.00 (it was \$1.41 before the isolated `low`-effort re-runs pooled in) when its actual `low`-effort routine cost is **\$0.38–0.67**. The per-cell routing table above is filtered by effort and does not have this problem; this summary table is a sort key, not a quote.

*(Table generated from `master.db` by `retort report optimal` — do not hand-edit between the markers.)* Each local stack's routine number is scoped to the languages it is **recommended** for (35B: Python/Go; 80B: Python/Go/TypeScript) — the full per-language truth, including the languages they fail, is in the matrix below. **On the hard task local models are now measured and both do poorly** — 35B **0.25**, 80B **0.00** (see the per-stack bullets). Rust local is unqualified (80B 0.33, near-misses).

> ### ⚠️ Local + hard task: the wall holds unattended, but a repair loop gets through
>
> The 0.00 below is the **unattended, first-attempt** number and it stands — [exp-50](docs/past-experiments.md) re-ran it and got **0/6 on first attempts**, matching exp-39 exactly.
>
> What exp-50 adds: with retort's **self-repair second chance** — the cell re-seeded with its own code plus the evaluation's critique — the 80B reached full req-coverage on **3 of 6** runs. Every pass was a second attempt; none was unattended. At half credit for a second-try pass that is a pass-proportion of **0.25** against a published 0.00.
>
> Read it as: **the 80B reliably gets ~11 of 12 capabilities and cannot close the last one alone, but closes it about half the time when told what is missing.** "Hard tasks → cloud" remains right for unattended use; a local stack *with a repair loop* is a different and more promising proposition.
>
> (The re-test was launched on a theory — a 30-turn agent cap — that turned out to be wrong: the old runs took 32–90 turns and nothing truncated them. Kept visible in the write-up.)

**Pick by task size — the two columns tell different stories:**

* **Haiku 5.5 at `low` — the new default for nearly everything, featured 2026-10-18.** 76/78 on the full 13×2 grid at n=3 (routine 38/39, hard 38/39; the misses were one csharp routine run, since recovered as a second-attempt pass after the #65 scorer fix, and one c hard run), at **\$0.01–0.09 a routine cell and \$0.14–0.71 a hard cell** — 8–30× below Opus 5.5 on routine and 6–9× below on hard. It is now the cheapest qualifying stack in 12 of 13 routine cells and 10 of 13 hard cells. Two cautions: it is **no faster** than Opus 5.5 on the hard task (~8 min a cell), and long hard sessions cross Haiku's **100K-prompt price tier (5×)**, so its hard cost is not its routine price scaled up. Needs **Claude Code ≥ 2.1.302** — 2.1.287 mispriced the model ~40× (exp-84).
* **Opus 5.5 — the hard-task pick when it must be right every time.** 1.00 in all thirteen languages on both tasks, at **\$1.33–\$2.73 and 3.5–12 min** a hard cell, run at `effort: low` (exp-75; the isolated re-run exp-79 cost \$2.25–\$3.72 on Claude Code 2.1.284 — see the caveat above). Against Opus 5 on the identical cell it is **3.5–5.8× cheaper and 2.9–5.3× faster** for the same 1.00. **Read the hard number as a screen:** it is n=2 per language (exp-75 plus its isolated re-run exp-79, all 26 at 1.00), where Fable 5 has 21 hard observations. It is the recommendation because nothing measured beats it on cost at 1.00, not because it is the most-replicated.
* **Fable 5 — the better-replicated hard-task alternative** at 1.00 across thirteen languages, n=21, but **~\$10.47 and ~18 min** a cell. Choose it over Opus 5.5 when you want the deeper evidence behind the 1.00 more than you want the 5× saving. Fable 5.2 at `low` also scored 1.00 in all thirteen languages at about half Fable 5's price (\$5.43 a cell, exp-97), but only once per cell, so it does not inherit Fable 5's depth, and it still costs about twice what Opus 5.5 does.
* **GPT-6.2 Sol at `low` — the cheapest hard-task stack in c and elixir, featured 2026-11-22.** It passed 25 of 26 cells through Codex (exp-98, n=1). The miss was hard-task C#, with no test framework (#74), and its routine C# pass came on the second attempt. On the hard task it costs **\$0.36–0.73 a run and ~8.5 min**, about 1.5× Haiku 5.5's price. It is featured only where Haiku falls short: **c**, where Haiku is 0.67 and the next 1.00 is Opus 5.5 at \$3.00, and **elixir**, where it undercuts Haiku's \$0.71. Both picks rest on one run each.
* **GPT-6.2 Astra at `low` — the fastest hard-task stack, not yet featured (exp-98).** 12/13 on the hard task at **\$0.68–1.26 and ~4 min** a cell, faster and cheaper than isolated Opus 5.5 `low` on every matched cell (1.1–4.1× on time, 1.3–5.2× on cost). Against GPT-6 Astra's isolated runs (exp-82) on the six cells both have run, it is **2.2–3.3× cheaper and 1.6–2.6× faster**, using 18–47% fewer tokens. Its one miss was C#, where it shipped tests with no test framework. It would be the pick when wall-clock matters more than the last cell, but it needs a clean C# re-run before it is featured.
* **GPT-5.6 Terra — kept for two cells.** Haiku 5.5 now dominates it on the hard task (0.97 at \$0.33 against Terra's **0.55** at \$1.00 — Terra fell from 0.79 when exp-81's isolated `low`-effort runs pooled in, 8 of 11 failing the factual gate). It survives because it is still the cheapest 1.00 for **go on the hard task** (\$0.39, n=1) and it still clears **csharp routine** at 1.00 (n=1), where Haiku is 0.83, GPT-6.1 Terra 0.67 and GPT-6.2 Sol 0.50. (It used to be listed for c on the hard task too, but it scores 0.75 there at default effort and 0.00 at `low`, and GPT-6.2 Sol now takes that cell.)
* **GPT-6.1 Terra at `low` — the cheapest cloud stack in c and objc, featured 2026-11-08.** It passed all thirteen routine languages through Codex (exp-92 at n=1, then n=3 in csharp, erlang, elixir, objc and swift), at **\$0.034–0.16 a run, median \$0.045, about 2 minutes**. That is about a fifth of 5.6 Terra's price, and it passed where 5.6 Terra missed (swift). Every run passed the spec. Its csharp (0.67) and python (0.50) cells are below 1.00 only because three passes came on the second attempt, after the first was zeroed by scorer bugs since fixed (#64, #65). Read those cells as understated. Not measured on the hard task.
* **Routine work is now a solved, near-free problem.** Every cloud stack here reaches ~1.00 on routine, so the only live question is price: **Haiku 5.5 at \$0.01–0.09** in most languages, **GPT-6.1 Terra at `low`** for c and objc (\$0.04), **Terra** for csharp, or **\$0 locally** on the 80B for Python, Go and TypeScript. Paying Opus prices for routine work buys nothing.
* **Qwen 80B local (`Qwen3-Coder-Next`, `context_threshold: 0.9`) — the best free stack**, and the only one that clears **Python 1.00 and Go 1.00** (exp-38, n=3 each). Its **TypeScript is 0.83**: three passes in three runs, but one needed the self-repair second chance, which counts half. TypeScript is the unlock: 0.33 below full context, 3/3 at 0.9. Slower than the 35B (~600 s routine). **Rust is 0.33 — near-misses, not stalls** (req-coverage 0.92; the code compiles and its tests pass, it misses 1–2 spec requirements). The other five languages → cloud: java/erlang near-miss, and **clojure/csharp/elixir score a genuine 0.00** — they cannot produce working code at all (diagnosed GENUINE, not harness). **On the hard task it is 0.00, verified config-invariant** (exp-39 at full context = 0/6, same as 0.7): Python reaches 11/12 capabilities but never 12.
* **ThinkingCap-Qwen3.8-27B local — the free stack for a 32 GB machine** (featured 2026-10-19, exp-88). A 4-bit DWQ build at **21 GB**, against the 80B's ~45 GB. On routine work it passed **every run in Python, Go, TypeScript and Java** — 1.00 in Python, Go and Java, and 0.83 in TypeScript, where one pass needed the self-repair second chance. **Java is a first for a local stack** (the 80B near-misses it), and Rust is 2/3, against the 80B's 0.33 (its miss was a genuine runaway generation). It is **1.5–3.6× slower than the 80B** (20–36 min a run), so pick it only when the 80B does not fit. It is the shorter-reasoning fine-tune of **Qwen3.8-27B**: the base model (exp-87) wrote equally good code and never declared itself done, so it ran into the 60-minute wall. Same oMLX + Hermes settings as below, plus `context_threshold: 0.9`. **The hard task is out of reach at its speed:** at ~11 tok/s it was still building (1,654 lines, no tests yet) when the 90-minute wall hit (exp-89).
* **Holo4-35B-A3B (screened, not featured, exp-91/96)** — H Company's agentic post-train of the 35B's own base, run from the official GGUF on llama.cpp. It is the **fastest local stack measured** (Python 106–141 s, a third of the 80B's time) and passed Python 3/3. The exp-96 re-measure settled the rest. Go is 3/3 but two passes came on the second try (credit 0.67), because the first attempt misses one spec requirement. TypeScript is 0/3 under Hermes v0.23.0, which writes hand-rolled test scripts no standard runner reads. Both are below the 1.00 bar, so for TypeScript use the 80B or a cloud stack.
* **Qwen 35B local — the faster free option for Python and Go only**, at **0.72 / 0.75**. Rust **0.18** and TypeScript **0.28** are unqualified, and on the hard task it scores **0.25**. Its blended routine figure (0.73) sits *below* both of its good languages because the blend includes the languages it fails — the clearest reason in this document to read the matrix rather than an average.

**Retired — dominated on every axis, and this document removes rather than demotes.** **Sonnet 5** (1.00/0.93 at \$1.10/\$7.64 against Haiku 5.5's 0.99/0.97 at \$0.05/\$0.33) and **GPT-5.6 Luna** (0.67/0.33; Haiku 5.5 clears every cell Luna clears, for less) were retired on 2026-10-18 by Haiku 5.5. **Opus 5** (1.00/1.00 but 3.5–5.8× Opus 5.5's hard cost), **Opus 4.8** (routine 0.98, hard **0.59** — a coin flip) and **Opus 4.7** (routine 1.00, hard **0.40**) are each beaten outright by a cheaper stack at equal or better reliability. They remain in the generated tables below because those are the measured record, but **none of them is the right answer to any question this page asks.**

> **The 80B's stall was a fixable config artifact, not a capability wall — and raising the compaction threshold is a graded lever, not a switch.** The intermittent hang was lcm compaction firing too early: at the default `context_threshold: 0.35` it compacts live context at ~92K, truncating the agent's working history mid-build so it loses the thread and thrashes to the wall. Raising it walks the results up:
>
> * **0.35 → 0.7** kills the Go stalls: over **9 Go runs** (exp-34/36) **0 stalls, Go = 8/9 = 0.89** (up from 0.67-with-2-stalls), and Python holds at **1.00** (exp-37). But TypeScript was still only 0.33 here.
> * **0.7 → 0.9 ("full context", compact at ~236K) unlocks TypeScript.** The full-9-language re-baseline at 0.9 (exp-38, n=3) gives **Python 1.00, Go 1.00, TypeScript 0.83** (3/3 passes, one on the second attempt) — TS goes from 0.33 to 3/3 because at full context the agent keeps its whole working history through the longer TS build instead of being compacted mid-stream. **So `lcm.context_threshold: 0.9` is now the recommended config for the 80B**, and the featured table reflects it (the 0.7 runs remain the larger-n Go evidence and the proof that the fix is graded).
>
> The cost of going to 0.9: a run that *can't* finish thrashes longer before failing (6 M tokens on a failed Rust/niche cell) — but those languages go to cloud anyway, so it doesn't touch the recommended Python/Go/TS path. (The same lever only *partly* rescues the 35B on Rust — exp-35: first-ever Rust pass at 0.7, but 2/3 still stall. And it doesn't help the hard task: exp-39 re-ran brazil at 0.9 and got the same 0/6 as 0.7, with Go now hitting the late-compaction stall — full context helps the easy languages, not the hard ceiling.)
>
> **The same lever partly explains the "Rust wall" — but only partly.** At 0.35 the 35B thrashes to the wall on *every* Rust run (clean 0.00). At 0.7 it scored its **first-ever Rust pass** (exp-35 rep1 = 1.00, at 113K context — exactly the regime 0.35 truncates), so Rust is *not* a pure capability wall. But **2 of 3 still stalled** at 0.7 — unlike the 80B (0/6), the 35B on Rust is only partially rescued. Net: raising `context_threshold` is a real lever for local non-termination, but its strength is model- and language-dependent — a clean fix for the 80B on Go/TS, a partial one for the 35B on Rust. Rust stays → cloud.

> **On the Opus 4.8 hard number.** 0.59 is an honest blend: a small clean run scored 1.00 (n=6) while a larger one scored 0.50 (n=36). The optimistic single-run figure is not representative — treat hard-task Opus 4.8 as a coin flip, not a sure thing.

---

## What to run, by language and task size

**Task size** is the axis that matters most, more than language:

* **Routine** — CRUD, glue, well-trodden patterns, a few interacting requirements.
* **Hard** — a novel domain, many interacting capabilities, real data, a protocol to implement correctly (our reference: an MCP server over six datasets, twelve required capabilities).

**Start from the per-language success rate, not a single headline number.** This is the matrix that matters — routine pass-proportion for each language × stack, `pass (n)`, generated from `master.db`. A blank cell means we have no qualified runs there. Read *down* a column to see where a model is weak (Opus 4.8 dips on Java; the 35B is weak on Rust and TypeScript; the 80B is 1.00 on Python/Go/TypeScript and 0.33 on Rust), and *across* a row to pick the cheapest stack that actually passes *that* language:

<!-- GEN:per-language-matrix START -->
| Language | Qwen4 35B local | Qwen4 MTP local | Muse Glimmer local | Opus 5.5 | Haiku 5.5 | Opus 5 | Fable 5 | Terra | Terra 6.1 | Sol 6.2 | Luna | Sonnet 5 | Opus 4.8 | Opus 4.7 | Qwen 35B local | Qwen 80B local | ThinkingCap 27B local |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **c** | 1.00 (2) | 1.00 (3) | 1.00 (2) | 1.00 (6) | 1.00 (4) | 1.00 (1) | 1.00 (1) | 1.00 (1) | 1.00 (2) | 1.00 (1) | — | — | 1.00 (1) | — | 0.50 (1) | — | — |
| **clojure** | 1.00 (2) | 1.00 (3) | 1.00 (2) | 1.00 (6) | 1.00 (5) | 0.50 (1) | 1.00 (3) | 1.00 (1) | 1.00 (1) | 1.00 (1) | — | — | 1.00 (6) | 1.00 (6) | 0.00 (4) | 0.00 (3) | — |
| **cpp** | 1.00 (6) | — | 1.00 (1) | 1.00 (6) | 1.00 (4) | 1.00 (1) | 1.00 (1) | 1.00 (1) | 1.00 (1) | 1.00 (1) | — | — | 1.00 (1) | — | 0.00 (1) | — | — |
| **csharp** | 1.00 (6) | — | 1.00 (1) | 1.00 (6) | 0.83 (3) | 1.00 (1) | 1.00 (1) | 1.00 (2) | 0.67 (3) | 0.50 (1) | — | 1.00 (3) | 1.00 (1) | — | 0.00 (4) | 0.00 (3) | — |
| **elixir** | 1.00 (2) | 1.00 (3) | 1.00 (2) | 1.00 (6) | 1.00 (5) | 1.00 (1) | 1.00 (1) | 1.00 (1) | 1.00 (3) | 1.00 (1) | — | — | 1.00 (3) | 1.00 (3) | 0.00 (4) | 0.00 (3) | — |
| **erlang** | 1.00 (2) | 0.50 (2) | 1.00 (2) | 1.00 (6) | 1.00 (6) | 1.00 (1) | 1.00 (1) | 1.00 (1) | 1.00 (3) | 1.00 (1) | — | — | 1.00 (3) | 1.00 (3) | 0.00 (4) | 0.00 (3) | — |
| **go** | 1.00 (1) | — | 1.00 (1) | 1.00 (32) | 1.00 (21) | 1.00 (10) | 1.00 (3) | 1.00 (10) | 1.00 (1) | 1.00 (1) | 1.00 (3) | 1.00 (3) | 1.00 (7) | 1.00 (6) | 0.76 (37) | 1.00 (3) | 1.00 (3) |
| **java** | 1.00 (1) | — | 1.00 (1) | 1.00 (6) | 1.00 (5) | 1.00 (1) | 1.00 (1) | 1.00 (1) | 1.00 (1) | 1.00 (1) | — | — | 0.83 (6) | 1.00 (6) | 0.25 (4) | 0.00 (3) | 1.00 (5) |
| **objc** | 1.00 (6) | — | 1.00 (1) | 1.00 (6) | 1.00 (3) | 1.00 (1) | 1.00 (1) | 1.00 (1) | 1.00 (4) | 1.00 (1) | — | — | 1.00 (1) | — | 0.50 (1) | — | — |
| **python** | 1.00 (1) | — | 1.00 (1) | 1.00 (32) | 1.00 (21) | 1.00 (26) | 1.00 (18) | 1.00 (10) | 0.50 (1) | 1.00 (1) | 1.00 (3) | 1.00 (3) | 1.00 (22) | 1.00 (21) | 0.73 (55) | 1.00 (3) | 1.00 (3) |
| **rust** | 0.67 (3) | — | 1.00 (1) | 1.00 (8) | 1.00 (7) | 1.00 (1) | 1.00 (3) | 1.00 (1) | 1.00 (1) | 1.00 (1) | — | 1.00 (3) | 1.00 (6) | 1.00 (6) | 0.14 (18) | 0.33 (3) | 0.67 (3) |
| **swift** | 1.00 (2) | 1.00 (3) | 1.00 (2) | 1.00 (6) | 1.00 (5) | 1.00 (1) | 1.00 (1) | 1.00 (1) | 1.00 (3) | 1.00 (1) | — | — | 1.00 (1) | — | 0.00 (1) | — | — |
| **typescript** | 1.00 (6) | 1.00 (1) | 1.00 (1) | 1.00 (8) | 1.00 (4) | 1.00 (1) | 1.00 (1) | 0.50 (1) | 1.00 (1) | 1.00 (1) | 0.00 (3) | 1.00 (3) | 1.00 (7) | 1.00 (6) | 0.32 (19) | 0.83 (3) | 0.83 (3) |
<!-- GEN:per-language-matrix END -->

**The language split: Python and Go run locally for free (on the 80B at full context; TypeScript reaches 0.83 there, one pass short of unattended), Java does on ThinkingCap-Qwen3.8-27B (3/3, exp-89); every other language means cloud.** The 80B (`Qwen3-Coder-Next`, at `context_threshold: 0.9`) is reliable on all three — **Python 1.00, Go 1.00, TypeScript 1.00** (exp-38, n=3 each) — the last only after raising compaction to full context (it was 0.33 below that). The 35B is the faster alternative but only on **Python 0.72 and Go 0.75**; it manages just **0.28** on TypeScript and **0.18** on Rust even at its tuned config, so its blended figure sits below both of its good languages — exactly why this document leads with the matrix, not an average. **Rust and the five niche languages (clojure/csharp/elixir/java/erlang) still go to cloud** — the 80B either near-misses (Rust 0.33, java/erlang) or can't produce working code at all (clojure/csharp/elixir score a genuine 0.00). So local has two stacks for Python/Go and one (the 80B at 0.9) that adds TypeScript.

**The hand-maintained per-language recommendation table that used to sit here has been deleted, not updated.** It recommended Opus 4.7 / 4.8 for routine work in ten languages and Fable 5 for every hard cell, while the generated routing table two screens above — built from the same database — said Terra, Luna and Opus 5.5. **Two tables in one document giving different answers is worse than one stale table**, because a reader cannot tell which is current. The generated table is the answer; it is regenerated from `master.db` on every experiment and cannot drift.

What the hand table carried that the generated one does not is the **prompt / testing method**, which is qualitative and comes from the prompt sweeps rather than the routing query. It collapses to one rule:

**Prompt / testing method — it matters only in proportion to how weak the model is.** **The prompt is a lever on a weak model and a no-op on a strong one.**

* **Strong models (all cloud, and the local 80B): flat line.** Every methodology passes — the 80B passes **every run under all four**, ATDD included, though one BDD and one ATDD pass came on the second attempt (0.83 each at half credit). Pick **neutral** and spend nothing on methodology ceremony; it's the cheapest and loses nothing.
* **Weak models (the local 35B): the prompt bites.** neutral/BDD 0.67, TDD 0.33, and **ATDD 0.00** — a weak model can't carry ATDD's front-loaded discipline and burns the run. So on the 35B: neutral (cheapest) or BDD, and **never ATDD**. (That ATDD was our one-paragraph paraphrase of the method.)
* **Dave Farley's own ATDD skill on Opus 5.5 (exp-83): reliability flat, test architecture transformed.** With his `msec:atdd-build` plugin skill, 12/12 pass — the same as neutral — while his course's own reviewer rates the tests **0.87 against 0.52** (0.96 at `high` effort, in every language). It costs about the same at `low` effort and +36–53% at `high`. It is a choice about *what tests you get*, not about reliability; see the [prompt blog](prompt-blog.md).

The takeaway: for *reliability*, reach for a disciplined methodology only when you're near a model's capability edge; on a model that clears the task comfortably, the prompt is ritual. If you want an acceptance-test architecture as a deliverable, use the real method (Dave's skill, at `high` effort), not a paraphrase in the prompt.

**The decision procedure:**

1. **Hard task, must be right unattended?** → **Opus 5.5 at `effort: low`** (1.00 across all thirteen languages, \$1.33–\$2.73 a cell). Want the deeper evidence behind the 1.00 instead of the 5× saving? → **Fable 5** (1.00, n=21, ~\$10.47).
2. **Hard task, cost matters?** → **Haiku 5.5 at `low`** (38/39 across thirteen languages, ~\$0.33 a cell — 6–9× below Opus 5.5). Its one miss was c; route c to **GPT-6.2 Sol at `low`** (\$0.52, n=1), which also undercuts Haiku on elixir (\$0.47).
3. **Routine, and you have the hardware?** → **Qwen 80B local at `context_threshold: 0.9`, \$0** for **Python and Go** (1.00 each; TypeScript 0.83). **Only 32 GB?** → **ThinkingCap-Qwen3.8-27B DWQ** (21 GB, 3/3 on all three, 1.5–3.6× slower). **Java, locally?** → ThinkingCap too (3/3; no other local stack clears it). The **35B** is faster but only Python/Go, at 0.72/0.75. Everything else → cloud.
4. **Routine, cloud?** → **Haiku 5.5 at `low`**, ~\$0.01–0.09 a cell in most languages; **GPT-6.1 Terra at `low`** for c and objc; **Terra** for csharp. Everything reaches ~1.00, so paying more buys nothing. Use the **neutral** prompt.
5. **Whatever you picked, pass `effort: low` unless its `low` fails your cell.** Six independent sweeps agree the top of the dial buys nothing measurable; on Opus 5.5 it costs 27× and takes 58× as long for an identical result.

---

## Configuration

Reliability is a property of the *stack*, not the model. A leading model on a bad configuration is not a leading stack. These are the settings each one requires.

### Local: Qwen4-35B-A3B on llama.cpp — the first local stack to clear every language

| | |
|---|---|
| **Model** | `ggml-org/Qwen4-35B-A3B-GGUF`, **Q4_K_M** (3 shards, 32.9 GB; rev `d41263c`) |
| **Serving** | **llama.cpp 1.1.1** (build 12977 or later — Qwen4 support landed in b12969): `--cache-type-k q8_0 --cache-type-v q8_0 --flash-attn on --parallel 1 --batch-size 2048 --ubatch-size 512`, all layers on the GPU. **Not oMLX 0.8.5** (see forbidden settings). |
| **Agent** | Hermes v0.23.0 with `lcm` at `context_threshold: 0.9`, `context_length: 262144` |
| **Sampling** | **Qwen's own thinking settings: `temperature 1.0`, `top_p 0.95`, `top_k 20`, `min_p 0`** (llama.cpp's own `min_p` default is 0.05; set it). This model is the exception to the temperature rule below. |
| **Hermes** | `agent.verify_on_stop: false`. With it on, Hermes writes a protected `.hermes/environment.json`; Qwen4 edits it and the unattended run stops to ask for approval. |
| **Wall** | **120 minutes.** Python, Go, TypeScript and C# take 4–14 min, but C, Clojure, Swift, Elixir and Erlang take 30–80; a 60-minute wall truncated three cells that had working code. |
| **Speed: MTP (featured as its own stack)** | MTP speculative decoding with the official sidecar: `--spec-type draft-mtp --spec-draft-model mtp-Qwen4-35B-A3B-Q8_0.gguf --spec-draft-n-max 3 -ngld 999`. Over two runs each (exp-103), C, Clojure, Swift and Elixir passed in **0.56× the time** (21–25 min against 34–47). That is about a 1.3× faster turn plus fewer turns. Erlang passed one of two (the other hit the 120-min wall; plain Qwen4 also misses there sometimes). TypeScript gained nothing. **On the hard task MTP gave no speedup** (exp-105a: python 58, go 93, typescript 70 min mean, 6/6 pass), because hard turns at about 130K tokens of context are bound by prompt processing, not decode. MTP changes the output (greedy text differs from plain decoding), so it is listed as a separate stack, `Qwen4-35B-A3B + MTP`. At equal \$0, the plain stack is preferred unless you have a time budget. |

Measured (exp-100/101): all 13 routine languages pass, typescript / csharp / cpp / objc at n=4 and rust at 2/3; on the **hard task** python, go and typescript pass (n=1) — the first local passes there. Since then (exp-101/105), plain Qwen4 has passed 6 of 8 hard runs and Qwen4 + MTP 7 of 7, at 40–110 minutes a run. The latest hard failure was new: the model's reasoning used up its output-token limit on every continuation and it never answered.

### Local: Qwen3.6-35B-A3B

| | |
|---|---|
| **Model** | `unsloth/Qwen3.6-35B-A3B-UD-MLX-4bit` (4-bit MLX, ~20 GB) |
| **Serving** | oMLX 0.5.0 · served from `~/models/<name>` |
| **Agent** | Hermes v0.18 with the `hermes-lcm` plugin (`context.engine: lcm`). **v0.20.5 measured equivalent** — exp-61 re-ran the featured Python cells on 0.20.5 and found the same requirement coverage (1.00) and maintainability, with duration ranges that overlap the 0.18.2 baseline almost exactly (m80: 137–300 s vs 137–284 s). The figures below stand on either version. **On ≥ 0.20 you must set `TERMINAL_CWD`** to the working directory — the oneshot agent otherwise runs in `$HOME` and writes nothing to the workspace. **v0.22.2 on Python < 3.14 needs `snowballstemmer` installed by hand** — it is declared only for ≥ 3.14 but imported unconditionally, so every tool call fails and the run scores a false zero (caught by a smoke run, 2026-10-18). |
| **Context** | `context_length: 262144` — set it explicitly; the default fallback is far lower |
| **Compaction** | `lcm.context_threshold: 0.9` **for the 80B** ("full context" — default 0.35 compacts at ~92K and causes intermittent stalls; 0.7 kills the stalls and 0.9 additionally unlocks TypeScript — see exp-34/38; env override: `LCM_CONTEXT_THRESHOLD=0.9`). The 35B is fine at 0.35. |
| **Hardware** | Apple Silicon, 64 GB. Raise the GPU wired limit: `sudo sysctl iogpu.wired_limit_mb=57344` |

**Sampling — this is not optional:**

```yaml
temperature:        0.6     # anything in 0.2–0.7; the requirement is: NOT 1.0
top_p:              0.95
top_k:              20
repetition_penalty: 1.0     # OFF. See forbidden settings.
```

**Harness settings that decide whether the model can work at all:**

```yaml
playpen_root:  ~/.retort/work   # NOT the system temp dir — see forbidden settings
timeout_minutes: 60             # a high wall: local models are slow, let good work finish
stall_minutes:   25             # kill unproductive loops, not slow-but-productive runs
```

**Operational — the local serving layer needs babysitting over long sessions:**

* **Restart oMLX between long runs.** After many hours of continuous serving, oMLX quality degrades — a normally-flawless language (Python is 21/21) starts throwing **fast all-zeros fails** (the model emits garbage in ~2 min). These look like a real result but are a serving artifact; the fix is to kill oMLX (the next run reloads a fresh server) — do it before any run whose result you intend to trust, and treat a sudden cluster of all-zeros on a reliable language as "restart the server," not "the model got worse."
* **Watch the disk — the paged-SSD cache is a trap.** oMLX's `--paged-ssd-cache` grows to its configured cap (a 120 GB default filled a 926 GB disk to 98% in one session) and, per exp-24, **it doesn't help these generation-bound runs at all** — set the cap small (~5–20 GB) or disable it. A full disk makes the agent's file writes fail → false zeros. `retort run` now does a **disk preflight** (aborts under 15 GB free, warns under 40 GB).
* **Configure Time Machine for a benchmarking box — or it will eat the disk.** On macOS/APFS, deleting a big cache doesn't free space if a Time-Machine **local snapshot** still pins the freed blocks (an hourly cadence pinned ~93 GB of already-deleted oMLX cache in one session). Two settings fix it, and everything large here is regenerable (models re-download from HF, the repo state lives in git), so exclude it all from backups:
  ```sh
  # exclude the big, regenerable, high-churn paths (‑p = sticky, survives recreation)
  sudo tmutil addexclusion -p ~/.cache/omlx-ssd     # oMLX paged-SSD prefix cache
  sudo tmutil addexclusion -p ~/.omlx/cache         # oMLX prefix-block cache
  sudo tmutil addexclusion -p ~/models              # MLX weights (re-download from HF)
  sudo tmutil addexclusion -p ~/.cache/huggingface  # HF download cache
  sudo tmutil addexclusion -p ~/.retort/work        # per-run playpens (transient)
  # reclaim space a snapshot is already pinning, now (df won't budge until you do):
  sudo tmutil thinlocalsnapshots / 100000000000 4
  ```
  Also drop the snapshot cadence from **hourly to daily** (e.g. TimeMachineEditor) so cache churn between runs can't pile up dozens of space-pinning snapshots. Exclusions shrink the backup and per-snapshot delta; the daily cadence caps how many pin space at once; thinning clears what's already stuck.

### Local: ThinkingCap-Qwen3.8-27B — for a 32 GB machine

Use **`bottlecapai/ThinkingCap-Qwen3.8-27B-MLX-4bit-DWQ`** (21 GB, first-party), not the base `Qwen3.8-27B`, which never terminated in exp-87. Serving, agent, context and sampling are as for the 35B above, with `lcm.context_threshold: 0.9`. Cap oMLX's paged-SSD cache (`--paged-ssd-cache-max-size 10GB`): uncapped, it reached 93 GB during exp-87.

### Local: Qwen3-Coder-30B-A3B-Instruct — which build

Not a featured stack (0.80 on routine python/go, below the 1.00 bar), but the build choice is decided and the wrong one is forbidden above. Use **`mlx-community/Qwen3-Coder-30B-A3B-Instruct-4bit-DWQ`** — 16 GB, zero stalls in 20 runs across four languages, and a pass rate statistically indistinguishable from the 30 GB 8-bit build (8/10 vs 7/10, p = 1.00). Not the 6-bit (0.40, 23 GB) and not the plain 4-bit. Same serving and agent settings as the 35B above; sampling `temperature: 0.6, top_p: 0.95, top_k: 20, repetition_penalty: 1.0`. See exp-64–69. A hard-task screen (exp-71, n=1) found DWQ stalling **0 of 2** there too, while plain 4-bit failed by an instant text-format tool call and a likely stall; neither passes the hard task.

### Cloud: Haiku 5.5, Opus 5.5, Fable 5, GPT-5.6 Terra, GPT-6.1 Terra, GPT-6.2 Sol

There is no single cloud winner — the pick is set by task size and budget (see the tables above): **Haiku 5.5 at `low`** for routine work and for hard work on a budget, **Opus 5.5 at `low`** for hard work that must be right every time, **Fable 5** when you want the better-replicated 1.00, **GPT-6.1 Terra at `low`** for the c and objc routine cells, **GPT-6.2 Sol at `low`** for the c and elixir hard cells, and **Terra** for the csharp routine cell.

| | |
|---|---|
| **Effort** | **`low`**, on every cloud stack, unless its `low` fails your cell. `claude --effort low`; `codex exec -c model_reasoning_effort=low`. This is the single largest cost lever on this page — 27× on Opus 5.5. |
| **Sampling** | Run the model as shipped. No tuning is required or recommended; unlike local, the provider's defaults are tuned for agentic use. |
| **Agent context** | Run the coding agent **clean** — without your personal MCP servers, plugins, hooks and instruction files. exp-78 measured the inherited setup at +39% cost, +36% wall-clock and +43% tokens on Sonnet 5.5 for identical results. Claude: `--strict-mcp-config --mcp-config '{"mcpServers":{}}' --setting-sources project,local` (not `--bare`, which drops OAuth). Codex: point `CODEX_HOME` at a fresh directory holding only `auth.json` — `--ignore-user-config` still loads `AGENTS.md`, and without isolation Codex agents called ruvnet-brain/ruflo tools ~240 times across exp-57–60. Add back only what the task needs, on purpose. |
| **CLI version** | Run the current CLI and record it — but check a new model id prices at `costBasis: list` on a smoke run first. Claude Code 2.1.282 mispriced Sonnet 5.5 ~1.9× and 2.1.287 mispriced Haiku 5.5 ~40×; codex-cli 0.156.1 rejected `gpt-6.1-sol` on a ChatGPT account. GPT-6.1 Terra ran on codex-cli 0.167.0 and Claude Code 2.1.319 (2026-11-06). GPT-6.2 Sol and Astra ran on codex-cli 0.171.0 (2026-11-22). On a ChatGPT plan, the Codex quota ran out twice during their hard-task grid. Retort stops cleanly at a usage limit and drops the interrupted cell rather than scoring it, and `--resume` continues once the quota resets. **After a macOS or Xcode update, check that `git` works before trusting any scheduled job**: macOS 27.2 left git refusing to run until the Xcode license was re-accepted, which silently stopped the daily model scan for 16 days. |
| **Prompt** | Plain *neutral*. On cloud models the prompt methodology is a flat line for reliability — don't pay for ceremony. Exception: if you want Dave Farley's four-layer acceptance tests, run his `msec:atdd-build` skill at `high` effort (exp-83: same reliability, conformance 0.96, +36–53% cost). |

The stack that matters on cloud is the agent around the model, not the model's knobs.

---

## Forbidden settings

Configurations that measurably degrade a stack. These are eliminated, not tuned.

| Setting | Why it is forbidden |
|---|---|
| **`repetition_penalty` > 1.0** | Any repetition penalty derails an agentic tool-calling loop — the model stops converging, stalls, and produces nothing. This holds even at 1.05, and even when the model's own card recommends it: model-card sampling is tuned for single-turn generation, not multi-turn agent loops. **Set it to 1.0.** |
| **`temperature: 1.0`** (server default) **on the Qwen3.x local stacks** | Costs roughly half the reliability of the Qwen3.6 35B / Qwen3-Coder stacks. Any value in 0.2–0.7 is fine; the precise value does not matter. **Not universal:** Qwen4-35B-A3B passed 13/13 at its vendor's 1.0 (exp-100). The rule is "measure the model's own setting, never inherit a server default", not "never 1.0". |
| **oMLX 0.8.5** | In exp-100 it produced agent-loop **repetition loops** in 14 of ~33 runs — Qwen4 (every failure) and the Qwen3.6 35B, which had never looped in ~330 earlier runs. llama.cpp with the same Hermes: 1 loop in ~29. It also seeds per-model sampling records (temp 1.0) that silently override the global settings. Stay on 0.5.0rc1 until upstream (#6044) is fixed. |
| **Playpen under the system temp dir** (`/var/folders/...` on macOS) | Agents refuse to write to paths they consider system-owned, so the agent cannot create files *in its own workspace* — and a run that writes nothing scores a false zero indistinguishable from an incapable model. Keep playpens under `$HOME`. |
| **Plain 4-bit `Qwen3-Coder-30B-A3B-Instruct-4bit`** | Stalls in an unproductive tool loop until the guard kills it in **80% of agent runs** (32/40 across exp-64/66/69). The `-4bit-DWQ` build of the same model is the same 16 GB and stalls in **0%** (0/20). This is a property of quantization *error*, not bit-count — the 80B's 4-bit build stalls at 0.04 — so it is a per-build verdict: measure the stall rate before trusting any new local build. |
| **An unrecorded stack** | A pass-proportion without the stack it was measured on is not a result. Capture versions, model revision hashes, sampling, agent config, and harness settings — every run writes a `provenance.json`. |

---

## Measured data (auto-generated)

These tables are regenerated from `master.db` by `retort report optimal` — run `retort report optimal --write optimal-blog.md` to refresh everything between the `GEN` markers. The leading stacks table above is generated the same way.

**Per language — cheapest stack that clears its reliability bar (routine task):**

<!-- GEN:per-language START -->
| Language | Routine → cheapest qualifying stack | Reliability | n |
|---|---|---:|---:|
| **c** | Qwen4-35B-A3B + MTP (local llama.cpp, $0) ($0) | 1.00 | 3 |
| **clojure** | Qwen4-35B-A3B + MTP (local llama.cpp, $0) ($0) | 1.00 | 3 |
| **cpp** | Qwen4-35B-A3B (local llama.cpp, $0) ($0) | 1.00 | 6 |
| **csharp** | Qwen4-35B-A3B (local llama.cpp, $0) ($0) | 1.00 | 6 |
| **elixir** | Qwen4-35B-A3B + MTP (local llama.cpp, $0) ($0) | 1.00 | 3 |
| **erlang** | Qwen4-35B-A3B (local llama.cpp, $0) ($0) | 1.00 | 2 |
| **go** | Qwen3-Coder-Next 80B (local, $0, ctx 0.9) ($0) | 1.00 | 3 |
| **java** | ThinkingCap-Qwen3.8-27B DWQ (local, $0, 21 GB) ($0) | 1.00 | 5 |
| **objc** | Qwen4-35B-A3B (local llama.cpp, $0) ($0) | 1.00 | 6 |
| **python** | Qwen3-Coder-Next 80B (local, $0, ctx 0.9) ($0) | 1.00 | 3 |
| **rust** | Muse Glimmer 1.5 30B (local llama.cpp, $0) ($0) | 1.00 | 1 |
| **swift** | Qwen4-35B-A3B + MTP (local llama.cpp, $0) ($0) | 1.00 | 3 |
| **typescript** | Qwen4-35B-A3B (local llama.cpp, $0) ($0) | 1.00 | 6 |
<!-- GEN:per-language END -->

**Prompt / testing method — the local sweep (on cloud the prompt is a flat line):**

<!-- GEN:prompt-method START -->
| Prompt | 35B pass | 80B pass |
|---|---:|---:|
| **neutral** | 0.67 (n=3) | 1.00 (n=3) |
| **BDD** | 0.67 (n=3) | 0.83 (n=3) |
| **TDD** | 0.33 (n=3) | 1.00 (n=3) |
| **ATDD** | 0.00 (n=3) | 0.83 (n=3) |
<!-- GEN:prompt-method END -->

---

## Keeping this current

Each new frontier or local model release triggers a qualification pass on the standard tasks. A stack is added only when it leads on an axis someone chooses along, and is removed when it no longer leads on any. The tables are regenerated from `master.db` by `retort report optimal`; run `retort report optimal --health` to check the data before trusting a refresh.

**Known data-pipeline gaps** the generator has to work around (it curates the qualified config in `FEATURED_STACKS` because master.db can't express it):

* **Historical local runs carry a blank `model`** — older runs recorded `agent: hermes-local` but no model, so ~250 rows are attributed to a stack only via their experiment slug. *Fixed going forward*: the harness now always records the resolved model (`stack_metadata()`), so exp-29 and later land with a real model id.
* **No sampling / context columns** — temperature, top_p, top_k, repetition_penalty are absent and `max_context_tokens` is populated only on the newest runs, so "the qualified config" can't be filtered from the data; the tuned experiments are named in the script instead.
* **experiment-11 isn't ingested** — it has no `retort.db` (an empty/aborted experiment).

Backfilling the historical blank-model rows and re-ingesting would let the generator drop its slug curation and become a plain group-by.

*Next review: on the next frontier release, or the next local model that fits 64 GB and tool-calls cleanly.*
