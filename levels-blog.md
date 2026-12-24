# Thinking Level: What Opus Actually Does With the Extra Time

*Published 2026-07-31 · updated 2026-12-23 — Adrian Cockcroft*

`--effort low|medium|high|xhigh|max` is the newest and largest cost lever in retort, and the least understood. [versions-blog.md](versions-blog.md) established *that* it costs; this page is about *what the model does* with the time, read out of the archived agent logs rather than inferred from the totals.

The short version: below the top of the dial Opus 5 **writes more**. At the top it stops writing and starts **revising** — re-reading its own code, re-running its own tests, editing what it already wrote. That switch is where the cost curve leaves the time curve, and on the routine task it buys nothing the gate can see.

Data: `adrianco/experiment-55`, Claude Opus 5 and GPT-5.6 Terra, python and go, five effort levels, 2 replicates on the routine task (bookshop) and 1 on the hard task (brazil). Every figure below is recomputed from the per-run databases and the archived `_agent_stdout.log` files.

---

## The dial, end to end

Claude Opus 5 on the routine task, python, mean of 2 replicates per level:

| `effort` | wall | cost | turns | tool calls | tokens | src lines | tests | `test_coverage` | `requirement_coverage` |
|---|---|---|---|---|---|---|---|---|---|
| low | 2.0 min | $0.76 | 16 | 15 | 452,552 | 192 | 10 | 0.98 | **1.00** |
| medium | 3.1 min | $1.04 | 21 | 20 | 648,077 | 219 | 18 | 0.98 | **1.00** |
| high | 5.9 min | $1.68 | 29 | 28 | 1,083,234 | 458 | 60 | 0.98 | **1.00** |
| xhigh | 11.9 min | $2.55 | 42 | 40 | 1,714,098 | 574 | 51 | 0.99 | **1.00** |
| max | **35.1 min** | **$19.21** | **175** | **220** | **15,814,628** | 944 | 78 | 0.99 | **1.00** |

Everything scales monotonically — time, cost, turns, tokens, lines, tests. The one column that never moves is the one the project scores on: **`requirement_coverage` is 1.00 at every level**. The task is fully implemented in two minutes for 76 cents, and it is still exactly fully implemented 33 minutes and $19 later.

Note the curve shapes differ. Wall clock grows **17×** from low to max; cost grows **25×**; tokens grow **35×**. Cost outruns time because the work per turn intensifies, not just the number of turns.

---

## The behavioural switch: from writing to revising

The totals don't say what changed. The tool mix does. Same runs, mean tool calls per run:

| `effort` | Write | Edit | **Edit:Write** | Read | Bash |
|---|---|---|---|---|---|
| low | 5 | 2 | 0.30 | 1 | 8 |
| medium | 5 | 4 | 0.80 | 1 | 10 |
| high | 12 | 3 | 0.24 | 2 | 11 |
| xhigh | 18 | 6 | 0.33 | 2 | 14 |
| max | 26 | **64** | **2.43** | **36** | **86** |

Through `xhigh` the pattern is stable and unremarkable: Opus writes files, runs the tests a handful of times, and stops. Writes outnumber edits roughly 3:1. More effort simply means more of the same — `high` writes 12 files where `low` wrote 5.

At `max` the shape of the work changes. Edits outnumber writes **2.4:1**, Reads jump **18×** (2 → 36), and Bash calls jump **6×** (14 → 86). It is no longer producing a solution; it is auditing one it already has — re-reading its own modules, re-running the suite, adjusting. Tool calls per turn also rise from ~0.95 (one action per turn, all the way up the dial) to **2.02**, meaning it starts batching parallel actions.

This is where the self-imposed extras appear, and *only* here. Across the ten python runs, mutation testing, subagent delegation and a hand-written OpenAPI document occur exclusively in the two `max` runs — never at `low` through `xhigh`. That matches what the [slowest passing run](tasks-blog.md) turned out to contain: a seven-module package, unprompted `ruff` linting, and mutation testing, for a books CRUD API.

**On the hard task, it revises at every level.** The full brazil sweep (n=1 per cell):

| brazil, python | wall | cost | turns | Edit:Write | src lines | tests |
|---|---|---|---|---|---|---|
| low | 18.7 min | $8.14 | 75 | 0.93 | 2,485 | 74 |
| medium | 25.9 min | $13.94 | 126 | 1.91 | 3,397 | 165 |
| high | 59.9 min | $45.34 | 231 | 2.11 | 5,000 | 185 |
| xhigh | 53.0 min | $29.37 | 190 | 1.28 | 5,438 | 208 |
| max | 67.1 min | $58.42 | 211 | 1.79 | 5,267 | 172 |

Read this next to the routine task and the difference is the *baseline*, not a switch point. On bookshop, Edit:Write sits at 0.24–0.80 for four levels and only crosses 1.0 at `max`. On brazil it is **above 0.9 at every level, including `low`** — the hard task is revision-heavy from the start, because a 12-capability MCP server over six overlapping CSVs cannot be written correctly in one pass at any budget.

*An earlier version of this page claimed the switch point "moves two levels earlier" on the hard task. That was written when only `low`/`medium`/`high` had run, and the completed sweep does not support it — Edit:Write goes 0.93 → 1.91 → 2.11 → 1.28 → 1.79, which is noise around a high baseline at n=1, not a progression. The honest statement is the one above: hard tasks revise throughout.*

The brazil `go` arm is the same story and contains the most expensive run this project has recorded: **98.2 minutes and $85.45** at `max`, producing 8,573 lines and 142 tests — for a cell that `low` also passed, in 16 minutes for $7.03.

---

## Does any of it show up in a measured response?

Only where there was headroom. Compare the same dial in go, where the test-coverage scorer is not already pinned at the ceiling:

| `effort` | python `test_coverage` | go `test_coverage` |
|---|---|---|
| low | 0.98 | 0.73 |
| medium | 0.98 | 0.74 |
| high | 0.98 | 0.76 |
| xhigh | 0.99 | **0.87** |
| max | 0.99 | **0.88** |

Python starts at 0.98 and has nowhere to go — the extra 33 minutes move it 0.01. Go starts at 0.73 and gains **15 points**, a real and monotonic improvement. So the honest answer is not "effort buys nothing", it is: **effort buys coverage exactly where coverage is missing, and nothing where it isn't.**

Everything else is flat or worse. `requirement_coverage` is 1.00 at all ten cells. Maintainability does not improve with effort — on python it reads 0.96 at `low` and 0.89 at `max`, because 944 lines are simply more to maintain than 192.

**Fable 5.1 turns the dial the other way (exp-65).** On the routine task across four languages, with twelve runs per arm and a paired design that crosses effort against language so no language artifact can masquerade as an effort effect, *default* costs **1.68× the wall-clock and 1.45× the money** of *low* — for test coverage that is statistically identical (exact paired permutation test over all 4,096 sign-flips: p = 0.0015 for time, 0.0010 for cost, 0.75 for coverage; eleven of twelve matched pairs favour low). Where Opus 5 buys fifteen points of go coverage by turning the dial up, Fable 5.1 buys nothing and pays 45% more. So the dial is not the same instrument across *models* any more than across vendors, and the operating point has to be measured per model rather than assumed. For Fable 5.1 it is low.

**A caution that turned out to be contamination (withdrawn 2026-10-04).** On the one cell Fable 5 and 5.1 have both run, 5.1 appeared to use 1.74× the wall-clock and 2.19× the tokens of 5.0 at low effort. Those 5.1 runs (exp-65) had inherited the host machine's MCP servers, plugins and personal instructions; 5.0's had not. Re-run isolated (exp-80), 5.1 uses **0.68× the tokens and 0.71× the money** of 5.0 on that cell, at 1.17× the wall-clock. The effort finding above stands — both of exp-65's arms carried the same contamination, and the isolated re-run shows `default` still costing more than `low`.

---

## The same five names mean different things per vendor

Run the identical sweep on GPT-5.6 Terra and the dial barely registers:

| `effort` | Terra cost | Terra tokens | Opus 5 cost | Opus 5 tokens | cost ratio |
|---|---|---|---|---|---|
| low | $0.16 | 182,387 | $0.76 | 452,552 | 5× |
| medium | $0.12 | 118,504 | $1.04 | 648,077 | 9× |
| high | $0.16 | 165,724 | $1.68 | 1,083,234 | 11× |
| xhigh | $0.17 | 157,287 | $2.55 | 1,714,098 | 15× |
| max | $0.29 | 278,882 | **$19.21** | **15,814,628** | **67×** |

Terra's whole range is $0.12–$0.29 — its `max` costs 2.4× its `medium`. Opus 5's `max` costs 25× its `low`. Both score 1.00 in all ten cells.

The two CLIs accept the same five words, which makes the factor look comparable. It isn't: `max` is a mild nudge on one vendor and a regime change on the other. Any cross-vendor comparison has to pin the *level* explicitly and still report cost, because matching the name does not match the behaviour.

---

## Update 2026-09-23: Opus 5.5 makes the dial steeper, not flatter

Opus 5.5 shipped on 2026-09-22 and was put through the same ladder — all six levels, Python and Go, three replicates a cell, 36 runs on the routine task. **Every one scored `requirement_coverage` 1.00**, which is the same saturation this page has reported since it was written, so once again the dial's effect shows up only in time and money.

The expectation going in was that a point release would *narrow* the ladder — that a better model would need less of the extra thinking. It did the opposite, and the reason is worth understanding.

| Python, routine task | Opus 5 | Opus 5.5 | change |
|---|---:|---:|---|
| low | 117 s · $0.75 | **35 s · $0.38** | 3.3× faster, 2.0× cheaper |
| medium | 159 s · $0.93 | 84 s · $0.59 | 1.9× faster, 1.6× cheaper |
| default | 270 s · $1.38 | 83 s · $0.59 | 3.3× faster, 2.4× cheaper |
| high | 380 s · $1.74 | 132 s · $0.79 | 2.9× faster, 2.2× cheaper |
| xhigh | 716 s · $2.55 | 675 s · $3.04 | no faster, slightly **dearer** |
| max | 1508 s · $11.73 | 2017 s · $10.26 | 1.3× **slower** |
| **low → max span** | **12.9× time, 15.6× cost** | **57.4× time, 26.9× cost** | ladder **steepened** |

The three significant rows — low, medium and high — sit at p = 0.018, which is the exact floor of what three-versus-five replicates can report, so they are as strong as this design can express rather than marginal. Go agrees on all five matched levels but has an n=1–2 baseline, so it corroborates rather than tests.

**The bottom of the dial fell; the top did not.** That is the whole shape of the result. The cheap operating points got roughly two to three times cheaper, `max` did not move in the same direction, and so the cost of leaving the dial turned up has about doubled. On a model where `low` already scores 1.00, the advice this page has given from the start gets stronger rather than weaker.

**`max` is also erratic in a way the means hide.** Its three Python runs took 1030, 1688 and 3333 seconds — a 3.2× range inside a single cell, against low's 34, 34, 38. That variance is why the `max` comparison is not significant, and it is arguably the more useful finding: at the top of the dial you cannot predict a run's completion time within a factor of three.

**`default` moved between releases.** On Opus 5 it behaved like `high` (270 s); on 5.5 it sits on `medium` (83 s). Anyone who never passes `--effort` is on a different rung than they were, without changing anything.

**One confound, stated plainly.** The Claude Code CLI moved 2.1.197 → 2.1.280 between the Opus 5 baseline and this run, and the CLI is the agent here — so agent version is confounded with model version and this is a *stack* comparison. Against that: a fixed harness saving would appear at every level, and the per-level saving runs −82 s, −75 s, −248 s, −41 s, **+509 s**. It changes sign, which constant overhead cannot. Settling it properly means re-running Opus 5's ladder on the current CLI.

---

## Update 2026-10-04: Sonnet 5.5 has the same shape, one notch cheaper

Sonnet 5.5 (exp-77) went through the identical ladder: Python and Go, six levels, three runs each, routine task. It passed 35 of 36; the miss was a `max` run killed at the 90-minute timeout. The shape matches Opus 5.5, flat and cheap at the bottom, explosive at the top, but every rung up to `high` is **2.1–3.4× cheaper than Opus 5.5's**: $0.18 → $0.27 a Python run from `low` to `high`, against $0.38 → $0.79. `default` again lands on `medium`, not on the `high` the documentation names. At `max` the advantage inverts: $9.56–$12.11 a run and 52–60 minutes, dearer and slower than Opus 5.5 `max`. The advice is unchanged and now applies to two models: run at `low`, and treat `max` as a different mode.

## Update 2026-10-18: Haiku 5.5, the same shape at a tenth of Sonnet's price

Haiku 5.5 (exp-84) went through the same ladder: Python and Go, six levels, three runs each. **All 36 runs scored 1.00** — the small model did not need the dial to clear routine work. At `low` it costs **\$0.011 a Python run and \$0.013 a Go run** (54 s and 98 s), about 9× below Sonnet 5.5 and 28× below Opus 5.5 on the same cells. `max` costs \$0.29–0.47 and 7–10 minutes: **25–36× the price of `low`**, for the same score. The top of Haiku's dial is far gentler in absolute terms than Sonnet's (\$5–18 and 26–63 minutes at `max`), but the ratio is the same story. That makes six models swept; none of them bought anything measurable above `low`.

## Update 2026-12-21: on a slow local model, the dial barely moves the clock

Muse Glimmer 1.5 30B runs locally through llama.cpp, which passes the effort to the model's chat template. Its default is xhigh. A one-prompt probe at `medium` halved the thinking: 2,350 reasoning characters against 5,300, and 870 completion tokens against 1,700. Across the 13-language routine grid (exp-117), it passed all 13 again, but took 202 minutes against 209 at the default. Calls dropped by 23%, but each call took longer to generate, 26 seconds against 22. Medium saved turns where the default had wandered (Python, Erlang, Swift, C++) and spent extra turns elsewhere (C, Clojure, C#, Java). For a model that generates at 16 tokens a second, the cost is generation speed, and the dial does not change it. Two caveats: the harness also moved from Hermes 0.23 to 1.0.8 between the two grids, and against same-harness second runs on five languages medium was about 20% faster, at one run per cell.


## Update 2026-12-23: Opus and Sonnet 5.6 flatten the dial

The 5.6 point releases reverse the 5.5 story. In exp-123, a 32-run half fraction on the routine task (Opus and Sonnet, 5.5 and 5.6, `low` to `xhigh`, four languages, two runs a cell), every run passed. **Opus 5.6 costs \$0.38, \$0.37, \$0.46 and \$0.54 a run from `low` to `xhigh`, a 1.5× span; Opus 5.5, re-run the same day, goes \$0.17 → \$1.66, nearly 10×.** At `xhigh` 5.5 took 24–27 turns and over a million tokens, and 5.6 took 8–10 turns and a quarter of that. Sonnet shows the same pattern, less strongly: 5.6 spans 2.7×, 5.5 7×. The catch is at the bottom of the dial. **At `low` each 5.6 costs about twice its predecessor**: it finishes in three or four turns, but writes about three times the output doing it. So the advice splits by version. On 5.5, `low` is still the cheap setting and the dial is expensive to turn. On 5.6, turning the dial up costs little, but `low` saves less than it used to. A no-tool reasoning probe confirmed the flag reaches 5.6: thinking tokens rose 4× from `low` to `max`. n=2 a cell, and on a task every setting passes.

---

## What to actually do with the dial

- **On routine work, leave it at `low`.** Ten of ten cells scored 1.00; `low` did it in 2 minutes for 76 cents. Everything above it is paying for revision of an already-correct answer. (On the 5.6 models the dial is nearly flat, so the saving from `low` is small; see the 2026-12-23 update.)
- **Raise it when a measured response has headroom** — the go coverage gain is real. That is a reason to go to `xhigh`, and the gain is already there at `xhigh` rather than `max`.
- **Raise it when the deliverable is a method, not just working code.** With Dave Farley's ATDD skill (exp-83, Opus 5.5, hard task), going from `low` to `high` lifts the course reviewer's conformance score from **0.77 to 0.96** in every language; with the neutral prompt the same step moves it only 0.48 → 0.56. Reliability is 1.00 at both settings either way — the extra thinking buys the test architecture, not the pass.
- **In a cheap-to-frontier climb, `medium` rarely rescues a model that failed at `low`.** In exp-109's staged build, the step from `low` to `medium` met the stage once in five tries (Opus 5.5 on Go). The other four were Haiku and Sonnet on Rust and Go, where `medium` missed the same requirements or new ones. Moving up a model at `low` met a stage once (Opus on Rust). That is one climb, so it is a pointer, but it matches the rest of this page: the dial buys revision, not knowledge the model lacks. **Supply the knowledge and the cheap step works.** In exp-110 the same Go stage gave Haiku `medium` the judge's finding on Haiku `low`'s attempt (file, line, suggested fix) and its code. It met the stage in 67 seconds for \$0.02. What was missing was the diagnosis, not the effort level. exp-114 repeated it on the Rust stage of the v0.1.0 docs: Haiku `medium`, handed Haiku `low`'s code and three findings, met all 23 requirements in 8 minutes for \$0.67.
- **Treat `max` as a different mode, not one more notch.** It is where the model starts auditing itself, where cost goes super-linear, and where it does work nobody asked for.

---

## Caveats

**n is small.** Two replicates per bookshop cell, one per brazil cell. The bookshop go `max` row is n=1 (13.3 min, $4.21) and lands *below* its own `xhigh` (18.4 min, $6.70) — almost certainly the missing replicate rather than a real inversion, so it backs no claim above. At n=1 the brazil Edit:Write ratios wander (see the correction above); treat the *level* of that ratio as the signal and its ordering as noise.

**One brazil cell has no cost.** Opus 5 / go / `medium` completed and scored 1.00, but its agent log was never written, so `_cost_usd` is NULL and tokens read 0. Every Opus total on this page is therefore a **lower bound** with one cell missing. Filed as a harness bug — a run that completes without usage telemetry should say so loudly, because a missing cost and a free run look identical in every downstream table.

**One measurement trap, recorded because it bit this analysis.** A Claude Code JSONL log can contain **more than one `result` record** — 2 of the 24 Opus runs here do. Reading `num_turns` from the last record alone undercounts: the 45.6-minute `max` run reports 94 that way when the true total is 116 + 94 = **210**. An earlier version of [tasks-blog.md](tasks-blog.md) and [experiments-blog.md](experiments-blog.md) published the 94; both are corrected. Directly counted `tool_use` blocks (256 for that run) are the more reliable measure and are what the tool-mix table above uses.
