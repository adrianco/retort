# The Experiment Index: What Was Measured, and What the Harness Was Doing at the Time

*Published 2026-07-30 · updated 2026-12-18 — Adrian Cockcroft*

An index, not an argument. Retort has recorded **2,031 runs (1,653 completed) across 135 experiment groups and 13 languages** (master.db, 2026-12-14); this page says what each group was for, where to read the detail, and — the part that matters most for reading an old number — **what the harness itself was doing at the time**. Several published figures moved because the tooling was fixed, not because a model changed.

Detail lives in [`docs/past-experiments.md`](docs/past-experiments.md). Current recommendations: [`optimal-blog.md`](optimal-blog.md) and the machine-readable [`optimal.json`](optimal.json). What the agents are asked to build, and the fastest and slowest passing run for each: [`tasks-blog.md`](tasks-blog.md). What's next: [`docs/future-experiments.md`](docs/future-experiments.md).

---

## The categories

| Category | The question | Experiments | Written up in |
|---|---|---|---|
| **Cloud models** | Which frontier model, at what cost and reliability? | `exp-1` (first grid: opus vs sonnet, 6 languages) · `exp-3/4/5/6/8` (Opus 4.6 → 4.7 → 4.8) · `exp-7` (**fast mode** as a factor) · `exp-10` (Fable 5) · `exp-15` (Sonnet 5) · `exp-46` (Opus 5, all 13 languages × both tasks) · `exp-48` (Fable 5 gap-fill) · `exp-53` (**Codex / GPT-5.6** — first non-Claude lineage) · `exp-55` (Terra vs Opus 5 at matched thinking levels) · `exp-77` (**Sonnet 5.5** across the effort ladder — 2–3× cheaper than Opus 5.5 up to `high`) · `exp-84` (**Haiku 5.5** ladder — 1.00 at every level) · `exp-85` (**GPT-6 Luna** at low, all 13 languages — 33/39) · `exp-86` (**Haiku 5.5**, all 13 languages × both tasks — 76/78, now the cheapest featured stack) · `exp-92/93` (**GPT-6.1 Terra** at low via Codex, all 13 routine languages pass; cheapest for c and objc) · `exp-94/95/97` (**Fable 5.2** at low, all 26 cells pass first try: routine ~\$0.94 a run, hard ~\$5.43, 1.3–2.7× Opus 5.5; not featured) · `exp-98` (**GPT-6.2 Sol and Astra** at low via Codex, 25/26 each: Sol now cheapest for hard-task c and elixir; Astra is the fastest hard-task mean measured, 255 s a run; both missed only hard-task C#, with no test framework) | [model](model-blog.md), [versions](versions-blog.md) |
| **Local models** | Can a laptop do this, and what does it take? | `exp-12` (Qwen2.5-Coder 7B via Ollama — first local run, n=1) · `exp-16/17/18` (Qwen3-Coder → Hermes → the lcm context engine) · `exp-20` (first all-9-language local sweep) · `exp-22/23` (Qwen-Next 80B, Devstral) · `exp-27/28` (sampling factorial, then the re-baseline) · `exp-29/30/33/36/37/38` (the 80B, language by language) · `exp-47` (gpt-oss-20b — first non-Qwen local lineage) · `exp-87` (Qwen3.8-27B — good code, never terminates) · `exp-88` (**ThinkingCap-Qwen3.8-27B** DWQ — 9/9 routine py/go/ts at 21 GB, the free stack for a 32 GB machine) · `exp-89` (ThinkingCap's reach: **java 3/3** — a local first — rust 2/3, hard task too slow at the 90-min wall) · `exp-91/96` (**Holo4-35B-A3B** on llama.cpp — fastest local python; go 3/3 but two on the second try; typescript 0/3 under Hermes v0.23.0, after two batches voided by harness faults) · `exp-100` (**Qwen4-35B-A3B on llama.cpp**: the first local stack to clear all 13 routine languages and the hard task; on oMLX 0.8.5 the same model looped) · `exp-103` (Qwen4 + **MTP speculative decoding**: the slow languages in 0.56× the time at n=2; erlang 1/2) · `exp-105a` (Qwen4 + MTP on the hard task: 6/6 but no faster, prefill-bound) | [harness](harness-blog.md), [model](model-blog.md) |
| **Config levers** | Same model, different stack — what actually moves? | `exp-34/35` (lcm `context_threshold` — the biggest local lever) · `exp-27` (temperature / top_p / top_k / repetition_penalty, Res IV) · `exp-24` (KV prefix cache — null: these runs are generation-bound, not prefill-bound) · `exp-16` (context 64K → 128K → 256K) · `exp-49` (**thinking level**) | [optimal](optimal-blog.md), [harness](harness-blog.md) |
| **Task difficulty** | Routine REST API vs a 12-capability MCP server | `exp-2` (introduces the hard task) · `exp-25/26` (hard task, local 35B) · `exp-31/39` (hard task, 80B — config-invariant) · `exp-50` (re-test with the turn cap removed) · `exp-106` (a third task, `plausibility-from-docs`, since 2026-12-17 labelled `plausibility-prerelease` for exp-106–113 because the task now seeds from the v0.1.0 docs: rebuild a real system from its PRFAQ, design doc and 16 ADRs; Opus 5.5 `low` reached 33/35 requirements in 27 min for \$6.90 and failed the spec gate) · `exp-107/108` (the same task as a cold-start ramp, then re-run with the ruvnet-brain MCP; nothing fully passed either time) | [model](model-blog.md), [tasks](tasks-blog.md) |
| **Prompt / method** | Does prescribing BDD/TDD/ATDD change the outcome? | `exp-13/14` (cloud, hard task) · `exp-19` (local 35B) · `exp-32` (local 80B — does a weaker model need the scaffolding more?) · `exp-83` (**Dave Farley's own ATDD skill** on Opus 5.5 — 24/24 pass either way, course-graded conformance 0.52 → 0.87) | [prompt](prompt-blog.md) |
| **Agent & tooling** | What drives the run, and what does it get to use? | `exp-11` (Gemini — first cross-*agent* design; scaffolded, never run) · `exp-53` (codex, where the agent factor actually landed) · `exp-44/45` (**graphify** knowledge-graph, frontier and local arms) · `beads` throughout · `exp-78` (**agent isolation**: the owner's inherited MCP servers/plugins cost +39% for nothing) · `exp-79..82` (isolated re-runs of the contaminated experiments; finished 2026-10-18 with Codex cut to low effort + Luna/Terra) · `exp-108` (**`tooling: ruvnet-brain`**: one MCP server given to every agent the same way; Haiku and Opus then depended on ruVector instead of reimplementing it, but none fully passed) | [optimal](optimal-blog.md), [harness](harness-blog.md) |
| **Routing** | Can a router trained on these results pick the stack for each cell? | `exp-99` (**metaharness as the routing agent**: ruvnet's `@metaharness/router`, trained on `optimal.json`, chose a \$0 local Hermes model or the cheapest cloud model+thinking level per language. 26/26 passed on the first attempt, \$0.72 routine and \$4.83 hard, against \$6.26 / \$29.66 for Opus 5.5 `low`, the cheapest fixed stack that clears all 13. Without the routine csharp outlier: \$0.23 for 12/12, the cheapest stack of all) · `exp-101` (the second turn of the loop: with Qwen4 in the feed, routine 13/13 for \$0.02 instead of \$0.72, at 5.4× the wall-clock; hard 12/13, a one-run \$0 route timed out) · `exp-102` (the same router with an evidence + time budget, `--min-n 2 --max-minutes 30`: routine 13/13 for \$0.25 in 131 min, the middle of the cost/time trade) · `exp-104` (same budget with Qwen4 + MTP in the feed: 13/13 for \$0.08 in 207 min, 10 of 13 languages local) · `exp-105` (the hard benchmark with `--min-n 2 --max-minutes 90`: 12/13 for \$4.23 in 356 min, no cheaper than fixed Haiku; on hard work, route cloud) · `exp-107` (cold start: `retort metaharness ramp` climbed from local Qwen4 to Opus 5.5 on the plausibility task, escalating only failed cells. Nothing fully passed; Haiku 5.5 and Opus 5.5 both reached 34/35, missing the same pinned-dependency requirement, at \$1.57 vs \$7.83) · `exp-108` (the same ramp with the ruvnet-brain MCP: the pinned dependency is met, but still nothing fully passes) · `exp-109` (**metaharness as the developer**: `retort metaharness develop` builds the task in three stages, climbing a model × effort ladder per stage and remembering each failure in Darwin's SimMemory. Rust met on Opus 5.5 `low`, Go on Opus `medium`, Lean on Haiku 5.5 `low` for \$0.62; \$19.78 over 15 attempts) · `exp-110` (the Go stage again, with the judge's findings fed to the next attempt and repair from the best failed code: Haiku `low` then Haiku `medium` repairing it, \$0.47 in 2 attempts against \$10.34 in 7) | [metaharness](metaharness-blog.md), [optimal](optimal-blog.md#or-let-metaharness-route-it), [harness](harness-blog.md) |
| **Self-repair** | Does a second attempt with the evaluator's feedback help? | `exp-21` (35B) · `exp-41` (80B, iteration 2) — an inline second chance now runs by default, at half credit | [model](model-blog.md) |
| **Quantization** | Does bit-width or scheme move *agentic* reliability? | `exp-64` (4- vs 8-bit: 0.10 → 0.70, and the 4-bit fails by *stalling*) · `exp-66` (tuned sampling does not rescue 4-bit: 0/20) · `exp-67` (6-bit: stalls are a threshold, pass-rate is linear — two curves) · `exp-68` (**DWQ**: same 4 bits, 0/10 stalls — it was error, not bits) · `exp-69` (generalises to rust/typescript, 0/20 vs 17/20 pooled) · `exp-71` (hard-task screen, n=1: DWQ 0/2 stalls, plain 4-bit a text-tool-call exit and a likely stall; 0/4 pass) · an archive re-read (the 80B's 4-bit stalls at 0.04: per-model, not per-bit) | [past-experiments](docs/past-experiments.md), [harness-blog](harness-blog.md) |
| **Point releases** | Does a new model version move time and cost, not just reliability? | `exp-65` (Fable 5.1 at low vs default effort: default costs 1.68× the wall and 1.45× the money for identical coverage, n=12/arm, exact paired test) · `exp-94` (Fable 5.2 vs isolated 5.1 at low: a 20% per-token price cut became a 2–17% per-run saving, because 5.2 used 1.2–1.8× the tokens) | [levels-blog](levels-blog.md) |
| **Large-repo tooling** | Does a code knowledge-graph pay off where it should most? | `exp-63` (Graphify on a real repo-to-Go port, n=3/arm: both arms 1.00, +21% tokens, no measurable benefit — and a design that could not have reached significance at any effect size) | [past-experiments](docs/past-experiments.md) |

Two candidates were **rejected before running**: Ornith-1.0-35B (vision-optimized, agent-hostile sampling) and Poolside Laguna XS 2.1 (architecture not in mainline serving). Both are documented with their gate-probe evidence at the end of [`docs/past-experiments.md`](docs/past-experiments.md), because a candidate ruled out cheaply is still a result.

---

## Harness changes that moved published numbers

Check this before comparing a number from one experiment against another. None of these involved a model changing.

| Era | Change | What it moved |
|---|---|---|
| exp-17 → exp-27 | **Three unrecorded stack variables at once** — playpen under `/var` (writes silently refused: 41/48 runs in exp-27, 6/6 in exp-26), oMLX `temperature: 1.0`, and context silently 128K while both the config and provenance read 256K | Every Hermes-era local result in this range is an understated **floor**, not a measurement. The exp-28 re-baseline supersedes them. It also overturned the "niche-language wall" — though exp-38 later confirmed clojure/csharp/elixir *are* genuinely 0.00 on a fixed stack. |
| exp-34 → exp-38 | **lcm `context_threshold` 0.35 → 0.9** | TypeScript on the 80B went 0.33 → 0.83 (every run passing; one on the second attempt, half credit). A config lever, not a capability. |
| exp-43 | **Test-command exit code as the universal pass signal**; 900s scorer timeout; process-group reaping | C/C++/Swift were being scored 0 for unparsed output, and leaked servers squatted ports and false-failed later cells. |
| exp-46 | **Run timeout 60 → 120 min** | Opus 5 is 3–5× slower and brazil cells average 47 min — the old wall was cutting off work in progress. |
| exp-46 | **pytest exit-code fallback** | A project whose 239 tests all passed scored `test_coverage=0` because its own pytest flags suppressed the summary line. |
| exp-49 | **`effort` became a factor** — and `aggregate` was silently dropping factor columns it didn't know | Everything before exp-49 ran at each CLI's default thinking level, uncontrolled; and all 63 exp-49 runs first landed in `master.db` *without* the very factor they were built to test. |
| exp-50 | **Hermes turn cap (30) never reconciled with the declared 200** | Local runs could be truncated mid-work and scored as model failures. |
| exp-53 | **Codex telemetry + per-token pricing** | Codex runs recorded 0 tokens, 0 turns and \$0 until the parser matched the real CLI event shape. Costs are now priced from published rates for every vendor, since Claude Max reports a price it doesn't bill and Codex reports nothing at all. |
| exp-55 | **`xhigh` was missing** from retort's effort levels | exp-49's "full sweep" had skipped a level that exists in both CLIs. |
| exp-78 | **The agent under test stopped inheriting the machine owner's setup** (MCP servers, plugins, hooks, personal instructions; Codex: a clean per-run `CODEX_HOME`) | Claude exp-63/65/74/75/77 and Codex exp-57–60/73/76 carried it — up to 446 tools, and Codex agents *called* them ~240 times. Costs, tokens and time from those runs read high (+39% cost on Sonnet 5.5); pass and coverage were unaffected. Each row now carries a derived `agent_context` label. |
| exp-77 | **Orphaned agent processes are reaped** after each run and at the end of an experiment | Ten servers agents had backgrounded were still running, aged 2 h to 68 days; one `uvicorn --reload` used ~9% CPU through 26 days of timing measurements, and others held ports 8000/3000. |
| exp-84/85 | **A new model id is smoke-run for `costBasis: list` before any grid** | Claude Code 2.1.287 billed Haiku 5.5 at ~40× list (2.1.282 had done the same to Sonnet 5.5 at ~1.9×); codex-cli 0.156.1 rejected `gpt-6.1-sol`. Policy: run the latest CLI, record it, verify the price. |
| exp-89 | **The stall guard watches the agent's per-turn session writes** (Hermes `state.db-wal`) | Hermes oneshot prints nothing until it finishes and read-only turns write no file, so a slow model making a turn every 2–4 min was killed at exactly 25 min as "stalled". A runaway generation (the plain-4-bit pathology) still writes nothing and is still killed. |
| 2026-10-19 | **Backlog fixes, each recorded as a GitHub issue** — second-chance passes count half in the published tables (#53), provenance records each preset's effective context and backend (#54), a failed re-run's archive is refreshed (#55), stall/hard-wall kills are stored and backfilled (#56), a CLI that misprices a new model id is flagged (#57), `graph_usage_score` is NULL when not applicable (#58), unrecorded OpenRouter upstreams are flagged (#47) | Each had let a reported number drift from what happened; #53 restated the board (the 80B's TypeScript 1.00 → 0.83). |
| exp-92/93 | **Three scoring bugs that failed passing work, all fixed** — #57's price check flagged every Codex run, because Codex records its list price as `list-price-per-token` (#63); a Python venv left by the agent got pytest but not the project's requirements (#64); and the C# scorer ran `dotnet test` on the *app* project when the app's `.csproj` sat at the root, so it found no tests (#65) | Passing suites were scored "tests did not run". An archive scan found the same C# layout in older runs: Haiku 5.5's routine C# went from 0.67 to 0.83, and an exp-60 run stayed failed on rescore (a real failure). |
| exp-94 | **Pick a baseline by experiment, not by model and effort** | Fable 5.2 first looked 31–49% cheaper per run than 5.1, because the 5.1 "baseline" pooled exp-65's contaminated runs with exp-80's isolated re-run. Against exp-80 alone the saving was 2–17%. A superseded experiment's rows stay in master.db, so a query that does not name the experiment can still pick them up. |
| exp-96 | **A slow run can be a hung tool, not a slow model; and killing the client may not stop the agent** | TypeScript took 35–60 min instead of 3–9 because `python3` on the agent's PATH hung at startup (a stale `.pth` into a blocked `~/Documents`), so every native `npm install` hung (#70). The llama.cpp log showed the server idle ~75% of the grid. Separately, Hermes v0.23.0 runs the turn in a background gateway, so a timed-out run kept working for 66 min through the next run (#69). Both are now checked or stopped per run. |
| exp-96 | **The agent and the scorer must run the same toolchain** | Hermes v0.23.0's login-shell terminal gave the agent Node 22 while the scorer ran Node 26. Three passing TypeScript suites (13/13 in the agent's terminal) scored "tests did not run", and `retort diagnose` called them genuine because it re-tests with the scorer's toolchain. Re-tested under Node 22, all passed. Retort now passes its PATH into the agent's shell (#71). |
| 2026-11-06 | **After an OS upgrade, check that git works** | macOS 27.2 made `git` refuse to run until the Xcode license was re-accepted. The daily model scan commits with git, so it stopped silently for 16 days. |
| exp-71 | **Hermes v0.22.2 needs `snowballstemmer` on Python < 3.14** | It is declared only for ≥ 3.14 but imported unconditionally, so every tool call failed in 32 s — 20 false zeros if the smoke run had not caught it. |
| exp-83 | **Go and Python coverage now follow the server process the tests start** | Acceptance tests that start the server and drive it as a subprocess scored Go `test_coverage=0` on a passing suite (failed as "tests did not run") and Python about a third low — biased against ATDD protocol drivers. Go and Python runs scored before exp-83 with that test shape read low. |
| exp-83 | **Plugin prompt levels (`atdd-skill`) excluded from the model board** | They add a plugin and its MCP server to the agent, a different stack from the bare model a board row names. |
| ongoing | **Attribution** — local runs wrote a blank `model`; experiment labels are now `<githubid>/exp#` | ~250 rows are identified by experiment slug rather than model id, and a stack predicate that enumerated local models *by exclusion* once counted exp-47's gpt-oss runs as the 35B's. |
| post-exp-55 | **Python workspaces get a provisioned venv** (`python`, `pip` and pytest on PATH) | Every earlier python run inherited a host with **no `python`** — only Homebrew's `python3`. The fastest recorded run of all three tasks, across two vendors and three models, spent a turn on `command not found` and a retry. Dependency installs were also luck: `pip` against a Homebrew interpreter fails `externally-managed-environment`, so whether an agent could install anything depended on whether it happened to build its own venv. And the scorer built a *different* interpreter than the agent's. Python runs before and after this are not turn-count comparable. |
| exp-62 → exp-100 | **Hermes `agent.verify_on_stop` silently ON, recorded as null** | Hermes' default is off. It was most likely left on by exp-62's verify-on preset, and `_effective_stack.json` read it at the wrong nesting, so every local run since may have run with it on unrecorded. Found when Qwen4 tried to edit the manifest it creates and the unattended run stopped for approval. Now pinned per preset and recorded. |
| exp-100 | **oMLX 0.8.5: per-model sampling records override the global settings; repetition loops** | Seeded at each model's own temperature (1.0), silently overriding retort's values, and 14 agent-loop repetition failures where older oMLX and llama.cpp had none in ~330 runs. Reverted to 0.5.0rc1; sampling is now pinned on the model record and checked. |

| exp-76 | **`retort recover` could not find the evaluation skill** — it resolves the skill by walking up from the *current working directory*, and recover's evaluation step does not run from inside the repo | A recovered run kept its metrics but got a **NULL `requirement_coverage`**, which reads downstream as *not a pass*. It would have published a perfect 5/5 python cell as **4/5** — a fabricated failure. Re-running `retort reevaluate` from the repo root graded it 1.00 immediately. |
| exp-75 | **The routing table mislabelled the thinking level** — a cell measured at exactly one level was flattened to the string `default` | `default` means *pass no `--effort` flag*, so the published table told readers to run a **dearer operating point than the one the numbers describe**. Opus 5.5's entire hard-task column said `default` while all 13 runs had used `low`. A wrong instruction, not a vague one. |
| 2026-09-24 | **`optimal.json` was 7 weeks stale** — it is committed for *other tools* to consume, and nothing errors when it rots | Downstream consumers were routing from a board that predated Opus 5.5, Sonnet 5's hard number and two 35B corrections. It now carries `generated_at` and `master_db_runs` so a consumer can tell. |

The shape that keeps recurring: **a failing model and a broken harness are identical in the scores.** `retort diagnose` exists to separate them, and the standing rule is that a surprising zero gets reproduced by hand before it gets published. The full post-mortems are in [Historical: harness bugs & the local re-baseline saga](docs/past-experiments.md).

---

## Conclusions that were retracted

Kept visible, because the corrections are more useful than the originals.

- **"Opus 5 is the only model that clears the hard task everywhere"** (exp-46) — withdrawn by exp-48. Fable 5 had never been *run* on 9 of the 13 languages; when it was, it cleared them at roughly half the price. An unrun cell and an unpassable cell look identical in a table.
- **"Newer Claude versions take steadily more turns"** — corrected by exp-49. Three generations sit at ~9–13 turns; the apparent trend came from one old experiment's figures, which don't replicate.
- **"Thinking level explains the cross-version cost gap"** — retracted by the experiment run to test it. The single run that motivated it (33 turns at `max`) did not replicate: 14, then 18.
- **"gpt-oss matches the 80B on Go at 3.6× the speed"** (exp-47, n=3) — removed at n=5, where Go fell to 0.80.
- **"The local hard-task wall is a turn cap"** (exp-50's whole premise) — wrong. `api_calls` is 1:1 with turns, not 3:1, so nothing had been truncated. The wall is real.

- **"Graphify costs 36% more tokens and 30% more wall-clock"** (exp-63, replicate 1) — dissolved by replicate 2, where the control arm's own variance nearly matched the gap. Then the harder lesson: with n=3 per arm there are only 20 ways to split the runs, so the smallest achievable p-value is 0.10 — that design could not have reached significance whatever the effect. One metric separated perfectly and still scored 0.100.
- **"The stall threshold sits below 6 bits"** (exp-67) — reframed by exp-68. Bit-count and quantization error move together in a bit-width ladder, so the phrasing assumed the answer; DWQ at four bits stalled 0 times in 10. Six-bit was merely the first rung whose error fell below the threshold.
- **"Quantization error at 4 bits destabilises the tool loop"** (exp-64, read as a claim about 4-bit builds generally) — qualified by 1,227 archived runs: the 80B's ordinary 4-bit build stalls at 0.04 on the same cells. True of *that* build, not of four bits.

Five of those eight came from reading a single run, or a single replicate, as a result.

---

## The slowest successful run

[tasks-blog.md](tasks-blog.md) shows the fastest and slowest passing run for each task. The slow end is the more instructive one, because nothing fails there either.

Both of these are the **same task** — `rest-api-crud`, python, a books CRUD API — and both score `requirement_coverage = 1.00`.

| | Fastest (Fable 5, `effort=low`) | Slowest (Opus 5, `effort=max`) | Ratio |
|---|---|---|---|
| Wall clock | 44.5 s | **45.6 min** | 61× |
| Cost | $0.86 | **$24.96** | 29× |
| Tokens | 105,745 | **18,448,183** | 174× |
| Turns | 7 | **210** (256 tool calls) | 30× |
| Source + test lines | 194 | **2,351** | 12× |
| Tests | 6 | **104** | 17× |
| `requirement_coverage` | 1.00 | 1.00 | — |
| `test_coverage` | 0.98 | 1.00 | |
| `maintainability` | 0.27 | 0.85 | |
| `token_efficiency` | 1.00 | 0.0019 | |

The slow run is **not a failure, and not slop**. It scores *better* on maintainability, idiomaticity and coverage. It built a seven-module package, ran `ruff` on itself unprompted, spawned a subagent, and performed **mutation testing** — on a books CRUD API. Every one of the judge's five findings is an `info` describing scope *beyond* the spec: a `PATCH` endpoint, filtering/sorting/pagination, a hand-written 304-line OpenAPI 3.0 document served at `GET /openapi.json`, WAL journaling and busy-timeouts on SQLite, and validation for NUL bytes and SQLite integer bounds.

Nobody asked for any of it. The task asked for five endpoints, a health check, and at least three tests.

**What actually goes wrong is that the gate cannot see the difference.** `requirement_coverage` is 1.00 for both, so pass-proportion — the headline metric of this whole project — rates a 44-second $0.86 run and a 46-minute $25 run as identical. That is correct by its own definition and still the most misleading number on the page unless you read cost beside it. `token_efficiency` is the response that *does* separate them, by a factor of 534.

**The dial also buys variance, not just cost.** Within exp-55, the same Opus 5 python cell run twice:

| `effort` | rep1 | rep2 | mean cost |
|---|---|---|---|
| low | 1.9 min | 2.2 min | $0.76 |
| medium | 3.0 min | 3.2 min | $1.04 |
| high | 6.2 min | 5.6 min | $1.68 |
| xhigh | 15.3 min | 8.6 min | $2.55 |
| max | **24.5 min** | **45.6 min** | **$19.21** |

At `low` the two replicates agree within 15%; at `max` they differ by 1.9×, and cost by 1.9×. Ten of ten cells score 1.00. On this task the thinking dial is a 25× cost multiplier that buys nothing measurable and becomes unpredictable at the top. *At n=2 the variance claim is suggestive, not established* — but the cost is not in doubt. Meanwhile GPT-5.6 Terra ran the same ten cells between 1.4 and 4.0 minutes for $0.10–$0.33, also 1.00 throughout.

One more thing the log shows: the slow run spent its opening turns probing the host interpreter and discovered that the preinstalled FastAPI was **broken** (pydantic v1 cannot build models on Python 3.14), then chose Flask instead. That is the environment leaking into the measurement again — and it is the same class of problem as the missing `python`, now addressed by [provisioning a clean venv per workspace](tasks-blog.md).

---

## Reading the numbers

**Pass-proportion** is the fraction of runs that *fully* implement the spec — every requirement on a pinned checklist, with tests that actually execute, verified by an independent LLM judge. A run that misses one requirement scores 0, not 0.9. Read a cell as *the probability that one unattended run comes out completely correct*.

Three things to check before trusting one: **`n`** (many cells are 1–3 runs, and results at n=1 have reversed repeatedly in this project), **the judge** (recorded per experiment in `master.db` since exp-53; `requirement_coverage` is one model's opinion, and only pools across experiments graded the same way), and **the language mix** (an all-language average silently compares models that were run on different sets of languages — the per-language matrix is the like-for-like view).
