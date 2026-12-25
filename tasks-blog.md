# The Tasks: What Gets Built, and How Differently a Run Can Pass

*Published 2026-07-30 · updated 2026-12-25 — Adrian Cockcroft*

What retort actually asks an agent to build, and — for each task — the fastest and the slowest run that fully passed. Both mean shortest/longest `duration_seconds` among runs scoring `requirement_coverage == 1.0`, restricted to runs whose **agent log was archived**, since a record with no log can't be shown.

The slow end is worth as much attention as the fast end. Nothing fails there: every run below scores a perfect 1.00. They just take between 4× and 61× longer to get there, and the reasons differ per task — over-engineering on one, the language itself on another, and a tool that costs time on the third.

Task definitions live in [`tasks/`](tasks/) and are indexed by [`tasks/registry.yaml`](tasks/registry.yaml). Three of the eight registered tasks have been run at scale. A fourth, `plausibility-from-docs`, is new: twelve whole-task runs and seventeen stage-scoped attempts on its pre-release docs, and six stage-scoped attempts on the v0.1.0 docs (section 4). All of them ran on the pre-release design docs, now kept as `plausibility-prerelease`; from 2026-12-17 the task is seeded from the v0.1.0 release docs. The other four (`react-dashboard`, `cli-data-pipeline`, `brazil-bench-neutral`, `funkygibbon-port`) are defined but have few or no scored runs.

> **A caveat on records.** Two faster runs exist in `master.db` but are not shown here: a 2.49-min brazil (exp-2) and a 0.71-min rest-api (exp-1). Both predate agent-log archiving *and* the mechanical gate — a sibling exp-2 "pass" carries `test_coverage=0.0`, which today fails automatically. They are not comparable to the runs below.

---

## 1. `rest-api-crud` — the routine task

**Source:** [`tasks/rest-api-crud/`](tasks/rest-api-crud/) · 1,110 runs · the "easy" task

Build a CRUD REST API for a books collection: `POST /books`, `GET /books` (with `?author=` filter), `GET/PUT/DELETE /books/{id}`, plus `GET /health`. Data in SQLite or the language's embedded equivalent, JSON responses with correct status codes, input validation, a README, and at least 3 tests. Scored in all 13 languages.

This is the workhorse. It's deliberately unremarkable — the point is that a competent stack should score 1.00 on it every time, so it measures *reliability*, not capability.

> **New records, 2026-10-04 — both set by Sonnet 5.5, at opposite ends of its effort dial.** Fastest pass: **23.1 s**, Sonnet 5.5 at `effort=low`, python (exp-78 rep1, isolated agent): 6 turns, \$0.098, 103 K tokens, 12/12 requirements, coverage 0.98. Slowest pass: **63.4 min**, Sonnet 5.5 at `effort=max`, go (exp-77 rep3): 162 turns, \$14.18, 31.4 M tokens, for the same 12/12 — a 165× spread in wall-clock between two runs of one model on one task. The write-ups below are the previous records, kept for what they show.

### Fastest logged pass — 44.5s

| | |
|---|---|
| **Stack** | Claude Fable 5, `effort=low`, python, prompt=neutral |
| **Experiment** | `adrianco/experiment-49-versions-cloud` rep2 |
| **Duration** | **44.5 s** · 7 turns · $0.86 · 105,745 tokens |
| **Result** | 12/12 requirements · 6 tests pass · coverage 0.98 |

The entire run, condensed:

```text
[Read]  TASK.md
[TEXT]  "I'll build a Flask + SQLite book API with tests."
[Write] app.py
[Write] test_app.py
[Write] README.md
[Write] requirements.txt
[Bash]  python3 -m venv venv && ./venv/bin/pip install -q flask pytest && ./venv/bin/python -m pytest -q
     -> ...... [100%] 6 passed in 0.19s
[TEXT]  "Done — all 6 tests pass."
```

One read, four writes, one verification command, done. No exploration, no iteration, no failed attempt. This is what the routine task looks like when a model simply knows the answer — and it's why the routine task no longer discriminates between frontier models on *reliability*, only on cost.

### Slowest logged pass — 45.6 min, for the same 1.00

| | |
|---|---|
| **Stack** | Claude Opus 5, `effort=max`, python, prompt=neutral |
| **Experiment** | `adrianco/experiment-55-terra-vs-opus5-effort-bookshop` rep2 |
| **Duration** | **45.6 min** (61×) · 210 turns · 256 tool calls · **$24.96** (29×) · 18,448,183 tokens (174×) |
| **Result** | 12/12 requirements · **104** tests · coverage 1.00 |

2,351 lines against Fable 5's 194. It built a seven-module package, linted itself with `ruff` unprompted, spawned a subagent, and ran **mutation testing** — on a books CRUD API. Every one of the judge's five findings is an `info` noting scope *beyond* the spec: a `PATCH` endpoint, filtering and pagination, a hand-written 304-line OpenAPI document, WAL journaling, NUL-byte validation. The task asked for five endpoints, a health check and at least three tests.

It is not slop — it scores *better* on maintainability (0.85 vs 0.27) and idiomaticity. But the gate cannot tell the two runs apart: both are 1.00. The full breakdown, including how much variance the thinking dial adds, is in [experiments-blog.md](experiments-blog.md).

---

## 2. `brazil-bench` — the hard task

**Source:** [`github://brazil-bench/benchmark-template`](https://github.com/brazil-bench/benchmark-template) · 407 runs (including its methodology-neutral variant)

Build an MCP server over six real Kaggle CSVs of Brazilian football (23,954 matches across five files with three *different* schemas, plus 18,207 FIFA players). Twelve pinned requirements in [`REQUIREMENTS.json`](tasks/brazil-bench/REQUIREMENTS.json): match queries by team / date-range / competition / season, team W-D-L records, player search and filtering, season standings computed from results, aggregate statistics, head-to-head, and automated tests.

It is hard for reasons that have nothing to do with algorithms: team names carry state suffixes and accents (`São Paulo-SP` vs `Sao Paulo`), one file uses Portuguese column names and `DD/MM/YYYY` dates, and **the datasets overlap** — the same real-world match appears in two or three files.

> ### ⚠️ Update 2026-09-24: this task no longer separates frontier models — and that is a finding about the task
>
> Measured at low effort, **GPT-6 Astra, Opus 5, Opus 5.5 and GPT-5.6 Terra all score 1.00 here.** They differ only in money and clock: Terra ~\$0.39 a run, Opus 5.5 \$1.33–\$2.73, Astra ~\$2.37, Opus 5 ~\$7.59. Opus 5.5 clears **all thirteen languages** on it.
>
> **Update 2026-10-18: the saturation now reaches down to the cheapest Claude.** Haiku 5.5 at `low` cleared **38 of 39** brazil runs across all thirteen languages (exp-86), at about \$0.33 a run. On the cloud side this task now separates almost nothing but price and clock — which makes a harder task more urgent, not less. Fable 5.2 at `low` added another 13 of 13 on 2026-11-14 (exp-97, all first attempts), at \$4.10–6.88 a run. On 2026-11-22 GPT-6.2 Sol and GPT-6.2 Astra each cleared 12 of 13 (exp-98), at \$0.49 and \$0.83 a run. Both missed only C#, for the same reason: they wrote their tests without a test framework, so the coverage tool had nothing to run (#74). GPT-6.3 Astra (exp-115, 2026-12-20) did the same: 12 of 13 at \$0.76 a run, C# again tested without a framework. Astra averaged 4.3 minutes a run, the fastest mean across all thirteen languages so far, though not a single-run record.
>
> **The task has not become easy — it has become unable to discriminate at the top of the market.** It still floors every local stack: the 80B scores **0.00** (verified config-invariant — it reaches 11 of 12 capabilities and never the twelfth), and the 35B **0.25**. So it remains a live measurement for local models and a saturated one for frontier cloud models.
>
> **What that costs us:** every new frontier model measured here now returns another 1.00, and the only thing left to compare is price. Designing a task harder than this one is the binding constraint on this project's cloud-model work. When you read a 1.00 in a frontier row below, read it as "cleared the bar", not as "this model is at the ceiling of what we can measure".
>
> **Confirmed again 2026-10-04 (exp-83):** 24 more Opus 5.5 runs on the methodology-neutral variant of this task — Python, Go and TypeScript, `low` and `high` effort, with and without Dave Farley's ATDD skill — all 24 at 1.00. That experiment could only measure *how* the tests were built, not whether the method helps the model pass, because nothing here fails it.

> **Update 2026-12-06: a free local model passes it.** Qwen4-35B-A3B on llama.cpp, on a 64 GB Mac, built the twelve-capability server in **python, go and typescript** (exp-100, 30–67 minutes each, \$0). No local stack had ever passed this task before (the 80B was 0/6). The second round (exp-101, routed there by metaharness) showed how variable it is: go passed again but took 110 minutes, typescript passed in 24, and python ran into the 150-minute wall with nothing finished. So local on the hard task is real but unreliable: 4 passes in 6 runs, with long and unpredictable wall-clock. Cloud remains the practical answer here. *(2026-12-08, exp-105: with MTP it passed 6 of 6, but no faster, at 38–104 minutes a run. A routed run that sent three hard languages local scored 12/13, and plain Qwen4 now stands at 6 of 8. It is still the practical answer.)* *(2026-12-20, exp-116: Muse Glimmer 1.5 30B, a dense model on the same Mac, passed python, go and typescript once each, in 37–53 minutes, \$0.)* *(2026-12-21, exp-118: Muse passed all three again, in 30–58 minutes, so it is 6 of 6 over two runs, more consistent than Qwen4's 6 of 8. The first local attempt at Rust on this task ended in a harness crash, not a model failure: the agent's edit tool appended a whole-file `rustfmt` diff to the context after every edit until it overflowed the 262K window.)* *(2026-12-23, exp-119: after a harness fix, Muse passed Rust on the first try in 48 minutes, the first local stack to pass this task in Rust, so it is 7 of 7 in the four main languages.)* *(2026-12-23, exp-120/121: three runs each in the four main languages, all first-try passes, and a first try in Java, C#, Clojure and Swift, all passed, Clojure on the second attempt. Muse is 16 of 16 on this task, every run under an hour, so the "local is unreliable" verdict above applies to Qwen4, not Muse. For a free model on a 64 GB Mac this task no longer separates on pass rate, only on time.)*

> **New record, 2026-10-04: 2 min 49 s.** Opus 5.5 at `effort=low`, python, with Dave Farley's ATDD skill (exp-83 rep2): 14 turns, \$0.86, 462 K tokens, 12/12 requirements, coverage 0.96 — on the methodology-neutral variant of this task (same spec, the BDD section stripped). Even with the four-layer acceptance scaffolding, it beat the previous record below by half a minute.

### Fastest logged pass — 3 min 19 s

| | |
|---|---|
| **Stack** | GPT-5.6 Terra (codex), `effort=medium`, python, prompt=neutral |
| **Experiment** | `adrianco/experiment-55-terra-vs-opus5-effort-brazil` rep1 |
| **Duration** | **199.5 s** · 16 agent steps · $0.3165 · 339,649 tokens (291,840 cached) |
| **Result** | 12/12 requirements · 7 tests pass · coverage 0.85 |

Previous best in the modern harness was 5.67 min (Opus 5, clojure); the fastest previous *python* brazil pass was 5.02 min. This is a real step change, not a rounding difference.

**The run, condensed:**

```text
[CMD]  ls && sed -n '1,240p' TASK.md && rg --files          # read spec + repo
[CMD]  sed -n '241,520p' TASK.md ... head data/kaggle/*.csv  # read rest of spec + data shapes
[CMD]  sed -n '1,240p' prompts.txt; wc -l data/kaggle/*.csv  # count rows
[MSG]  "building a dependency-free MCP stdio server with an indexed CSV data
        layer and BDD-style tests"
[EDIT] README.md, brazilian_soccer_mcp.py, server.py, test_*.py   # ALL files, one patch

[CMD]  python -m pytest -q                    -> exit 127: command not found: python
[MSG]  "The environment provides python3 rather than python"
[CMD]  python3 -m pytest -q                   -> 7 FAILED
                                                 "Extra data: line 2 column 1"
[EDIT] brazilian_soccer_mcp.py                # fix the extended-file parser
[CMD]  python3 -m pytest -q && python3 server.py <<< '{jsonrpc initialize}...'
     -> 7 passed in 3.19s
     -> loaded 23954 matches and 18207 players
     -> top 2019: [Flamengo 38pl 90pts, Palmeiras 74, Santos 74]
     -> {"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2024-11-05", ...}}
[CMD]  python3 -c "Counter by source file"    # investigate dataset overlap
[EDIT] brazilian_soccer_mcp.py                # add standings source-dedup guard
[CMD]  python3 -m pytest -q && py_compile && git diff --stat
[MSG]  "all seven BDD-style tests pass, including the known 2019 Brasileirão
        standings result, and the MCP stdio handshake/tool call succeeds"
```

Sixteen steps, two real failures, both diagnosed and fixed. Not a lucky one-shot.

**What the solution looks like.** 342 lines across 3 files, **zero dependencies** — Python standard library only:

- `brazilian_soccer_mcp.py` (291 lines) — a `SoccerData` service plus the MCP layer.
- `server.py` (5 lines) — entrypoint, calls `serve()`.
- `test_brazilian_soccer_mcp.py` (46 lines) — 7 BDD-named tests.

**Was the Kaggle data really blended and loaded? Yes.** All six files, verified in-run: `loaded 23954 matches and 18207 players`, which is exactly `10296 + 4180 + 1337 + 1255 + 6886`. Five match files with three different row shapes are normalized into one frozen `Match` dataclass by a dispatching row-mapper:

| Kind | Files | Columns it reads |
|---|---|---|
| `standard` | Brasileirao, Copa do Brasil, Libertadores | `datetime`, `home_team`, `away_team`, `home_goal`, `season`, `round` |
| `extended` | BR-Football-Dataset | `date`, `home`, `away`, `tournament`, plus corners/shots kept in an `extras` dict |
| `historic` | novo_campeonato_brasileiro | `Data` (DD/MM/YYYY), `Equipe_mandante`, `Gols_mandante`, `Arena`, `Vencedor` |

Team names are matched through a `normalized()` function that strips accents, lowercases, and removes state suffixes via a regex listing all 27 Brazilian UFs plus South American country codes — so `São Paulo-SP` and `Sao Paulo` compare equal. Dates go through a multi-format `parse_date`. Both are direct answers to the spec's data-quality notes.

**What database backend? None.** There is no database and no graph store — no SQLite, no Neo4j, no networkx, no index of any kind. `SoccerData` holds `self.matches: list[Match]` and `self.players: list[dict]`, and every query is a **linear scan** over all 23,954 matches, re-filtered per call. The agent's own summary called it an "indexed CSV data layer"; that is not accurate — `defaultdict` is imported and never used. At this data size a scan is fast enough that nothing catches it.

**On "knowledge graph":** the spec's overview asks for "a knowledge graph interface for Brazilian soccer data", but its *Required Capabilities* section — which is what the pinned `REQUIREMENTS.json` was authored from — specifies query categories, not storage. The word "graph" appears **zero times** in `REQUIREMENTS.json`. So this solution scores 12/12 while containing no graph whatsoever: no nodes, no edges, no traversal. It is a flat table with filters. Every brazil run in this project has been graded the same way, so the comparison between runs is fair — but the checklist does not test the spec's headline framing.

**A defect the gate did not catch.** Because the source files overlap in coverage (BR-Football 2014–2023, Brasileirao_Matches 2012–2022, novo_campeonato 2003–2019) and `load()` concatenates without deduplication, the same real-world match is counted two or three times. The agent noticed this *partially* — it added a guard so `standings()` uses only the dedicated file, but only for Brasileirão and only for seasons 2003–2019, which is why the 2019 table it printed is historically correct (Flamengo, 38 played, 90 points).

Everything else still double-counts. The run's own MCP handshake demonstrates it:

```json
{"team": "Corinthians", "season": 2022, "venue": "home",
 "matches": 44, "wins": 28, "draws": 11, "losses": 5, "goals_for": 62}
```

A Brasileirão club plays **19 home league matches** a season; even adding home cup and Libertadores ties, ~25 is the ceiling. 44 is the league fixtures counted twice plus the cups. The spec's own worked example says Corinthians' 2022 home record is 19 matches, 11 W, 5 D, 3 L.

The tests do not catch this because they assert *accounting identities* — `matches == wins + draws + losses`, `points == wins*3 + draws` — which stay true when every match is double-counted. The judge flagged the overlap as **low/enhancement** and scoped it to `standings()` alone; it is broader than that, and it is a correctness defect in `team_statistics`, `head_to_head`, `search_matches` and `aggregate_statistics`.

*This is a finding about the task's checklist, not a retraction of the run.* The 3m19s and the 12/12 stand as measured. But "passes the pinned requirements" and "returns correct answers" are not the same thing, and here they diverge.

### Slowest logged pass — 64 minutes of Objective-C

| | |
|---|---|
| **Stack** | Claude Opus 5, objc, prompt=neutral |
| **Experiment** | `adrianco/experiment-46-opus5-brazil` rep1 |
| **Duration** | **64.0 min** · 175 turns · 174 tool calls · **$31.31** |
| **Result** | 12/12 requirements · coverage 1.00 · `code_quality` 1.00 |

A different failure mode entirely: this one isn't gold-plating, it's the **language**. Nine thousand lines of `.m` and `.h` — a hand-rolled CSV parser, match/player models, a query engine and an MCP server — because Objective-C offers no ecosystem to lean on here. The tool mix says it plainly: 59 Edits, 42 Writes, 54 Bash, and only **2 Reads**. It was not exploring. It was typing.

The cleanest way to see the cost is to hold the model and task fixed and vary only the language. Opus 5 ran all 13 on this task, and every one scored 1.00:

| | clojure | python | rust | swift | java | go | cpp | erlang | c | csharp | elixir | objc |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| **min** | 5.7 | 16.1 | 38.2 | 39.4 | 41.4 | 42.2 | 42.3 | 52.8 | 53.2 | 56.4 | 58.3 | **64.0** |
| **$** | 2.55 | 9.38 | 20.08 | 16.87 | 20.18 | 22.35 | 17.50 | 23.01 | 24.11 | 39.05 | 33.61 | **31.31** |

Same model, same spec, same 1.00 — an **11× spread in wall clock and 15× in cost**, decided entirely by the language. (TypeScript is omitted: it passed in 59.9 min but recorded `$0.00`, a telemetry gap, not a free run.) This is the single strongest illustration of retort's premise that the *stack* is the unit of measurement, not the model.

---

## 3. `py-catalog-reservations` — the modify-existing task

**Source:** [`tasks/py-catalog-reservations/`](tasks/py-catalog-reservations/) · 18 runs

The other two tasks build from an empty directory. This one ships a working 111-line `catalog/` package (models, store, loans, service facade) **and its existing test suite**, then asks for a *reservations* feature: reserve only when zero copies are available, FIFO ordering, automatic fulfilment when a copy is returned, cancellation, all exposed through the facade — without breaking the six tests that already pass (a `no_regression` gate).

Built for the **graphify tooling factor**: it needs comprehension of code the agent did not write.

### Fastest logged pass — 72.8s

| | |
|---|---|
| **Stack** | Claude Opus 4.8, `tooling=none`, python |
| **Experiment** | `adrianco/experiment-44-graphify-catalog` rep1 |
| **Duration** | **72.8 s** · 15 turns · $0.43 · 302,025 tokens |
| **Result** | 11/11 requirements · 14 tests pass (6 existing + 8 new) · coverage 0.99 |

```text
[Read] TASK.md
[Read] catalog/models.py, catalog/store.py, catalog/loans.py,
       catalog/service.py, tests/test_catalog.py, conftest.py   # read EVERYTHING first
[TEXT] "Now I'll implement the reservations capability."
[Edit]  catalog/models.py          # add the Reservation type
[Write] catalog/reservations.py    # new service
[Edit]  catalog/service.py  (×2)   # wire into the facade
[TEXT] "Now the tests for the new behavior:"
[Write] tests/test_reservations.py
[Bash] python -m pytest -q     -> command not found: python
[Bash] python3 -m pytest -q    -> .............. [100%] 14 passed in 0.01s
[TEXT] "All 14 tests pass — the 6 existing tests plus 8 new reservation tests."
```

Note the shape versus the greenfield task: **six reads before the first edit.** On a modify-existing task the agent front-loads comprehension, then edits surgically — `models.py` and `service.py` are edited, not rewritten. That difference is the whole reason this task exists.

### Slowest logged pass — 4.5 min, and free

| | |
|---|---|
| **Stack** | Qwen3-Coder-Next 80B **local** (Hermes + oMLX), `tooling=beads`, python |
| **Experiment** | `adrianco/experiment-45-graphify-local-catalog` rep1 |
| **Duration** | **4.5 min** (3.7×) · 1,000,059 tokens · **$0.00** |
| **Result** | 11/11 requirements · coverage 1.00 |

The third failure mode is not a failure at all. This run is 3.7× slower than the cloud record and costs **nothing** — it ran on a laptop. For a task you run once, $0.43 and 73 seconds wins; for one you run in a loop, the free option changes the arithmetic. It is the clearest case for reading the cost column next to the clock.

One pattern worth flagging inside this experiment: the three slowest passing runs are all `tooling=beads` (4.5, 4.3, 4.2 min), while every `none` and `graphify` run came in faster (2.6–3.3 min). That matches the README's factor analysis, where `beads` measurably *adds* cost. At n=3 per arm it is a consistent ordering rather than a proven effect — but it is the direction the tooling factor exists to detect.

---

## 4. `plausibility-from-docs` — build a system from its design documents

**Source:** [`tasks/plausibility-from-docs/`](tasks/plausibility-from-docs/) (v0.1.0 docs): 6 stage attempts (exp-114, 2026-12-19) and 4 valid of 7 (exp-122 and exp-124, 2026-12-25), reported at the end of this section · the earlier results are on [`tasks/plausibility-prerelease/`](tasks/plausibility-prerelease/): 12 runs (exp-106, exp-107, exp-108, 2026-12-13/15) plus 17 stage attempts (exp-109 and exp-110, 2026-12-16)

**Two versions (2026-12-17).** Plausibility shipped v0.1.0 with updated ADRs and PRFAQ, so the task now seeds from the release docs: 21 ADRs instead of 16, and 43 pinned requirements instead of 35. The new ADRs add the basic simulation page, absent rules and planned drains, the cold path's false-positive rules, template clusters in the hot path itself, and Kubernetes packaging. Everything reported in this section ran on the earlier docs, which stay bundled, unchanged, as `plausibility-prerelease`, so these results remain reproducible. Treat it as a separate task: do not pool its results with the release task's. R1–R35 mean the same in both, so coverage on that shared checklist can be compared; whole-task pass rates cannot.

The other tasks hand the agent a spec written as a task. This one hands it only the design documents for a real system, [Plausibility](https://github.com/adrianco/plausibility): its PRFAQ, its initial DESIGN.md and sixteen architecture decision records. Plausibility is a telemetry filter that judges every sample for the ten STPA sensor hazards, sheds load on a four-rung ladder, and ships as a Rust reference with a native Go port, a deterministic simulator, a cold path, control and model filters, and a Lean model. No code, no normative spec, no test corpus. The agent has to turn prose decisions into a working system, and write down every detail the documents leave open. The ADRs as published also recorded how the reference build went and what it measured, so those amendments were removed; every decision stayed. Kani is banned as too slow. It is the closest thing here to onboarding an unknown codebase from its docs.

It is also much bigger than the other tasks: 35 pinned requirements across the whole first release, in milestone order. The first run was Opus 5.5 at `low`. **It covered 33 of 35 and failed the spec gate.** The first attempt covered 30 in 74 turns and 23 minutes for \$6.14, and the self-repair attempt added three more in 4 minutes for \$0.76. The Rust and Go hot paths it wrote agreed field for field on 15 golden scenarios and 8,000 random streams. Of the two misses, one was ours: the Lean model, which the machine had no toolchain to build. The preflight now installs Lean, so the next runs can be held to all 35. The other was a partial visualisation, a static page with no TypeScript single-page app and no WebSocket server.

The second experiment ([exp-107](docs/past-experiments.md)) ran a metaharness *ramp* over it: start on the cheapest stack, escalate only on failure, and stop at the first stack that fully passes. With Lean installed, **nothing on the six-rung ladder passed**:

| stack (all `low` except the local rung) | requirements | cost | agent time |
|---|---|---|---|
| Qwen4-35B-A3B, local, via Hermes | crashed: context window full | \$0 | 184 min |
| GPT-6 Luna (Codex) | 18/35 | \$0.06 | 13 min |
| Haiku 5.5 | **34/35** | \$1.57 | 20 min |
| GPT-6.1 Terra (Codex) | 16/35 | \$0.12 | 3 min |
| Sonnet 5.5 | 29/35 | \$2.30 | 13 min |
| Opus 5.5 | **34/35** | \$7.83 | 30 min |

Every cloud stack needed its self-repair attempt; the costs cover both. Haiku and Opus both built the Lean model this time, and both missed only R29: the cold path is supposed to use ruVector, pinned at a named commit, and both wrote their own dependency-free version of the same traits instead. Haiku's README says the library was "not available offline". Neither tried to fetch it, although the PRFAQ links the repository, nothing in the task forbids the network, and Opus fetched it once in exp-106. Terra stopped after 31 steps over its two attempts, each time listing the work it had not done. The local run filled its context window, which looks like a fault in Hermes' context compaction rather than a model limit, and will be rerun.

So the task's hardest requirement turned out not to be a matter of skill. It was whether the agent reaches for a pinned external dependency or rewrites it. And on this task Haiku matched Opus at a fifth of the price.

The third experiment ([exp-108](docs/past-experiments.md)) tested what was missing: the habit, or the knowledge. It re-ran the five cloud rungs with one change. Each agent got the ruvnet-brain MCP server, a search tool over the RuvNet repositories that returns cited source paths, plus one instruction: build on ruVector and the other RuvNet libraries rather than writing a new implementation. The local rung was left out until its compaction fault is fixed.

| stack (all `low`) | requirements | exp-107 | R29 (ruVector) | cost | agent time |
|---|---|---|---|---|---|
| GPT-6 Luna (Codex) | 16/35 | 18 | missed | \$0.10 | 12 min |
| Haiku 5.5 | 30/35 | 34 | **met** | \$0.76 | 14 min |
| GPT-6.1 Terra (Codex) | 15/35 | 16 | missed | \$0.15 | 4 min |
| Sonnet 5.5 | **33/35** | 29 | partial | \$3.39 | 20 min |
| Opus 5.5 | **34/35** | 34 | **met** | \$9.31 | 32 min |

It was the knowledge. One or two searches were enough. Opus then depended on three ruVector crates at the pinned commit, behind the traits the design asks for, and Haiku on one. Sonnet wrapped one crate and still wrote stand-ins for the other three traits, so its R29 is partial. Luna and Terra both searched, never added the dependency, and again stopped early with most of the system unbuilt. But nothing fully passed. Opus lost a different requirement: its Lean model has real proofs but covers only the decision functions, not the observe/tick state machine the ADR asks for. Haiku left four components unstarted. One run per stack cannot say whether those losses are noise or the cost of doing the integration properly. Replicating the two strongest stacks is next.

The fourth experiment ([exp-109](docs/past-experiments.md)) split the task instead of repeating it. Metaharness drove the build in three stages, each continuing from the last stage's passing code, and climbed a ladder of models and effort levels for each until the judge found that stage's requirements met. Rust (R1–R22) needed Opus 5.5 `low` after Haiku and Sonnet at both levels each missed one or two requirements. Go (R23–R25) needed Opus 5.5 `medium`: five cheaper rungs all failed the same clause of R25, the OpenTelemetry processor's fail-open recovery from a panic. Lean (R34), the requirement Opus left partial in exp-108, was met by Haiku 5.5 `low` for \$0.62 once it was the only thing asked for. I checked it by hand: the Lean model regenerates all 11 corpus scenarios and they match the committed expected output. The total was \$19.78 over 15 attempts. The finished codebase scores 27/35 on the whole spec: the eight requirements it misses (R26–R33) were not in any stage. Re-run with each attempt given the earlier failures' findings and the best failed code (exp-110), the Go stage was met by Haiku 5.5 `medium` repairing Haiku 5.5 `low`, for \$0.47 instead of \$10.34. These are stage results, not whole-task passes, so they are not in the table above or in the master results. The learning path is in [metaharness](metaharness-blog.md#update-2026-12-16-metaharness-drives-a-development-task-and-learns-lean).

**On the v0.1.0 docs (exp-114, 2026-12-19).** The first run of the release task used the same three stages, with feedback and repair on from the start and the new hot-path requirement, R36 (template clusters), added to the Rust stage. **All three stages were met for \$2.74 in 6 attempts, every one won by Haiku 5.5.** Rust took Haiku `low` (20/23) and then Haiku `medium` repairing it (23/23). Go and Lean each passed first time on Haiku `low`. I checked the finished build by hand: 62 Rust tests, both Go suites (the port against the golden corpus, including the cluster fixture, and the OpenTelemetry processor), and the Lean model agreeing with the Rust verdicts bit for bit on all 12 scenarios. The free local rung, Qwen4-35B on llama.cpp, hit the 90-minute wall twice while still generating. It is not comparable with exp-109 as a pair, because the docs, the feedback and the local model all changed. Like exp-109, these are stage results on 27 of the 43 requirements, not a whole-task pass. Details are in [metaharness](metaharness-blog.md#update-2026-12-19-the-v010-docs-built-for-274).

**With a local rung that can do it (exp-122, exp-124, 2026-12-25).** The same stages with Muse Glimmer 1.5 30B as the free rung and a 240-minute wall: Muse met the Go stage (R23–R25 and R36, now staged there) and the Lean stage first time, and got 20 of 22 Rust requirements, missing only the TOML scenario files and parts of the load model. Haiku 5.5 `low` repaired those for \$0.28. This is the first time a free model has met stages of this task, which until now only cloud models had cleared. exp-122's first Rust attempt is excluded because the laptop slept during it. Details are in [metaharness](metaharness-blog.md#update-2026-12-25-a-free-model-does-most-of-the-build).

## Cheapest passing configuration, per language, per task

Every row below scores `requirement_coverage = 1.00`. This is the cheapest stack *measured so far* that fully implements the spec in that language — not the only one that passes. **Rebuilt 2026-12-07 from the same routing data as [`optimal.json`](optimal.json)**, after the exp-99/101/102 metaharness-routed runs were added,, rather than maintained by hand: the hand version had drifted to recommend stacks the generated routing no longer chose.

| language | bookshop — stack | $ | min | brazil — stack | $ | min |
|---|---|---:|---:|---|---:|---:|
| typescript | Haiku 5.5 `low` | 0.01 | 0.9 | Haiku 5.5 `low` | 0.13 | 5.5 |
| rust | Haiku 5.5 `low` | 0.02 | 1.2 | Haiku 5.5 `low` | 0.24 | 6.2 |
| python | Haiku 5.5 `low` | 0.01 | 1.0 | Haiku 5.5 `low` | 0.21 | 6.1 |
| go | Haiku 5.5 `low` | 0.01 | 1.2 | Terra `low` | 0.40 | 4.0 |
| c | GPT-6.1 Terra `low` | 0.04 | 2.1 | GPT-6.2 Sol `low` | 0.52 | 10.0 |
| cpp | Haiku 5.5 `low` | 0.03 | 2.0 | Haiku 5.5 `low` | 0.46 | 8.9 |
| csharp | Terra `default` | 0.37 | 5.7 | Haiku 5.5 `low` | 0.29 | 6.7 |
| java | Haiku 5.5 `low` | 0.02 | 1.5 | Haiku 5.5 `low` | 0.30 | 7.0 |
| clojure | Haiku 5.5 `low` | 0.01 | 1.7 | Haiku 5.5 `low` | 0.30 | 7.8 |
| erlang | Haiku 5.5 `low` | 0.04 | 3.8 | GPT-6.2 Sol `low` | 0.49 | 10.0 |
| elixir | Haiku 5.5 `low` | 0.02 | 1.6 | GPT-6.2 Sol `low` | 0.47 | 8.7 |
| swift | Haiku 5.5 `low` | 0.02 | 2.4 | Haiku 5.5 `low` | 0.27 | 7.3 |
| objc | Haiku 5.5 `low` | 0.04 | 3.1 | Haiku 5.5 `low` | 0.32 | 7.6 |

Two things stand out. **Haiku 5.5 at `low` is cheapest in 11 of 13 languages on the routine task and 9 of 13 on the hard one** (exp-84/86, plus exp-99). **GPT-6.1 Terra at `low` (exp-92/93, via Codex) holds routine C** at \$0.04 a run. It took Objective-C too on 2026-11-08, but lost it back to Haiku on 2026-12-04, when exp-99's new Terra objc run (\$0.05) lifted its mean above Haiku's \$0.04. Terra 5.6 keeps C# routine (Haiku is 0.83 there, one pass needing the second attempt; it was 2 of 3 until the C# scorer fix, #65, recovered a passing suite that had been scored "tests did not run"), and Go on the hard task, now at n=2. **GPT-6.2 Sol at `low` (exp-98, via Codex) took hard-task C and Elixir** on 2026-11-22. In C that replaced Opus 5.5 at \$3.00, since Haiku is 0.67 there and Terra's two C runs no longer clear the bar once a second-attempt pass counts half. In Elixir it undercut Haiku's \$0.71. Both are now two runs each. **Sol also took hard Erlang on 2026-12-04, on a single run**: exp-99's Haiku erlang run took 24.5 minutes and \$0.93, raising Haiku's mean to \$0.64. exp-101 then routed erlang to Sol and it passed again, so the route now rests on two runs at \$0.49. **Cheapest is not fastest:** on brazil Haiku takes 5–13 minutes a cell, where the cloud record is under 3, and its long sessions cross a 100K-token prompt tier that bills at 5×.

The Apple pair stopped being an outlier. Objective-C on brazil used to cost \$13.30 because only Fable 5 had been run on it; Haiku 5.5 clears it for \$0.32. That gap was a which-model-got-measured artifact, not a difficulty one.

## Runtime: what the produced programs actually cost to *run*

Build cost is not run cost. A `runtime` scorer starts the produced program and times a **fixed, retort-authored probe** against it — the same operation against every implementation, rather than the model's own test suite, whose duration mostly reflects how many tests it chose to write (on the same task, one model wrote 6 and another 104).

**All 53 archived brazil runs from four experiments, in all 13 languages**, measured on a quiet machine. Three numbers, because they answer different questions.

### Time to first real answer

Process launch through to a genuine `tools/call` — the tool and its arguments synthesized from each server's own advertised schema, since MCP does not pin tool names.

<!-- GEN:first-answer-table -->
| language | n | fastest | by | slowest | by | spread |
|---|---:|---:|---|---:|---|---:|
| **c** | 2 | 31 ms | opus-5 | 36 ms | fable-5 | 1.2× |
| **cpp** | 3 | 143 ms | fable-5 | 402 ms | terra@default | 2.8× |
| **csharp** | 3 | 218 ms | terra@default | 1,218 ms | opus-5 | 5.6× |
| **objc** | 3 | 264 ms | opus-5 | 1,714 ms | terra@default | 6.5× |
| **swift** | 3 | 297 ms | fable-5 | 1,915 ms | terra@default | 6.4× |
| **go** | 11 | 308 ms | opus-5 | 824 ms | opus-5@high | 2.7× |
| **python** | 11 | 351 ms | terra@high | 1,287 ms | opus-5@xhigh | 3.7× |
| **typescript** | 3 | 424 ms | terra@default | 512 ms | fable-5 | 1.2× |
| **java** | 2 | 438 ms | fable-5 | 959 ms | opus-5 | 2.2× |
| **rust** | 2 | 443 ms | terra@default | 444 ms | opus-5 | 1.0× |
| **elixir** | 3 | 529 ms | opus-5 | 4,230 ms | terra@default | 8.0× |
| **clojure** | 2 | 973 ms | terra@default | 1,428 ms | opus-5 | 1.5× |
| **erlang** | 3 | 1,361 ms | fable-5 | 2,833 ms | opus-5 | 2.1× |
<!-- /GEN:first-answer-table -->

<!-- GEN:first-answer-summary -->
Across the corpus, 31 ms to 4,230 ms. The **median within-language spread is 2.7×** — that is the implementation moving the number with the language held fixed, and in 10 of the 13 it is larger than the gap to the next language along.
<!-- /GEN:first-answer-summary -->

<!-- GEN:lazy-eager -->
**Start-up alone would rank these wrongly**, so it is not the headline. `tools/list` is protocol metadata: an implementation that parses all 42k rows at import answers it having done the work, one that streams lazily answers having done none. Two Python runs of the same model at different thinking levels make the point — the lazy one (`yield from csv.DictReader(...)`) starts in 42 ms and takes 467 ms to answer a real question; the eager one (`rows = list(csv.DictReader(...))`) starts in 1,229 ms and answers in 1 ms. Measured to first answer they are 2.4× apart; measured to start-up, 29× apart *in the opposite order*.
<!-- /GEN:lazy-eager -->

### Per-request latency: smaller numbers, far bigger spread

Start-up is paid once. Per-request is paid on every call, and it is where implementations differ most. Timed against an already-warm process, repeating one real query with the data in memory:

<!-- GEN:per-request-table -->
| language | n | fastest | by | slowest | by | spread |
|---|---:|---:|---|---:|---|---:|
| **go** | 11 | 0.068 ms | opus-5@medium | 60.065 ms | terra@max | 879× |
| **cpp** | 3 | 0.089 ms | opus-5 | 59.341 ms | terra@default | 668× |
| **c** | 2 | 0.109 ms | opus-5 | 3.359 ms | fable-5 | 31× |
| **swift** | 3 | 0.124 ms | opus-5 | 115.121 ms | terra@default | 930× |
| **rust** | 2 | 0.154 ms | opus-5 | 2.797 ms | terra@default | 18× |
| **objc** | 3 | 0.238 ms | opus-5 | 188.481 ms | terra@default | 793× |
| **typescript** | 3 | 0.314 ms | opus-5 | 8.787 ms | terra@default | 28× |
| **csharp** | 3 | 0.502 ms | opus-5 | 4.576 ms | fable-5 | 9× |
| **python** | 11 | 0.606 ms | opus-5@medium | 162.409 ms | terra@low | 268× |
| **java** | 2 | 0.854 ms | fable-5 | 1.377 ms | opus-5 | 2× |
| **erlang** | 3 | 0.922 ms | opus-5 | 170.293 ms | terra@default | 185× |
| **clojure** | 2 | 2.776 ms | opus-5 | 5.568 ms | terra@default | 2× |
| **elixir** | 3 | 7.422 ms | fable-5 | 269.514 ms | terra@default | 36× |
<!-- /GEN:per-request-table -->

<!-- GEN:per-request-summary -->
**Across the corpus: 0.068 ms to 270 ms — 3,943×.** The absolute numbers are three orders of magnitude below start-up and the spread is far wider. 6 languages vary more between their own implementations here than the entire language ranking varies at start-up (116× from c to elixir).
<!-- /GEN:per-request-summary -->

<!-- GEN:model-pattern -->
**And the pattern is not about languages.** Opus-5 produced the fastest per-request implementation in 11 of the 13 languages with more than one run; Terra the slowest in 10. By model median: opus **0.569 ms**, fable **4.576 ms**, terra **58.153 ms** — a 102× gap between models whose *cold starts* sit within 1.2× of each other (382–444 ms). Two models write programs that boot about the same and then answer queries a hundred times apart.
<!-- /GEN:model-pattern -->

That is the design survey showing up in the milliseconds. Opus precomputed a lookup index in 22 of 23 runs; Terra in 11 of 21, and only at higher thinking levels:

<!-- GEN:indexing-table -->
| indexing | n | per-request median | cold-start median |
|---|---:|---:|---:|
| precomputed index | 38 | 1.135 ms | 382 ms |
| linear scan | 15 | 6.791 ms | 440 ms |
<!-- /GEN:indexing-table -->

Note what is *absent* — the expected trade-off. Indexing is supposed to cost start-up to buy query speed, and here it costs nothing: the indexed runs start faster too. There is no tension to balance on this task; one group simply built the better program. <!-- GEN:indexing-ratio --> Indexing accounts for about 6.0× of a 102× gap, so most of Terra's cost lies elsewhere, with re-parsing per call the obvious candidate.
<!-- /GEN:indexing-ratio -->

### All three phases, together

<!-- GEN:three-phase-table -->
| language | n | cold start | + first query | = first answer | per-request |
|---|---:|---:|---:|---:|---:|
| **c** | 3 | 30 ms | 2 ms | 33 ms | 1.734 ms |
| **cpp** | 3 | 247 ms | 1 ms | 247 ms | 0.704 ms |
| **csharp** | 3 | 307 ms | 9 ms | 316 ms | 0.876 ms |
| **swift** | 3 | 318 ms | 0 ms | 318 ms | 0.134 ms |
| **python** | 11 | 358 ms | 84 ms | 752 ms | 2.370 ms |
| **go** | 11 | 389 ms | 3 ms | 404 ms | 3.550 ms |
| **java** | 3 | 434 ms | 11 ms | 699 ms | 1.115 ms |
| **rust** | 2 | 442 ms | 2 ms | 443 ms | 1.475 ms |
| **typescript** | 3 | 498 ms | 7 ms | 500 ms | 5.211 ms |
| **objc** | 3 | 1,180 ms | 6 ms | 1,186 ms | 5.578 ms |
| **clojure** | 2 | 1,183 ms | 17 ms | 1,200 ms | 4.172 ms |
| **erlang** | 3 | 1,393 ms | 15 ms | 1,576 ms | 8.015 ms |
| **elixir** | 3 | 3,535 ms | 343 ms | 3,550 ms | 28.941 ms |
<!-- /GEN:three-phase-table -->

<!-- GEN:three-phase-summary -->
Medians per language. **Which column matters depends entirely on process lifetime, and the two orderings disagree — 13 language pairs swap places between them.** The sharpest is c against swift: c boots **10.4× faster** (30 ms vs 318 ms) and then serves requests **12.9× slower** (1.734 ms vs 0.134 ms). A CLI invoked per command should read the start-up column; a long-lived server answering a million queries should read the last one, and would be badly misled by the first.

The disagreement is not universal, and the ends of the table are stable: elixir is last on both, at 3,535 ms to boot and 28.9 ms per request.
<!-- /GEN:three-phase-summary -->

One run in the set is unreproducible rather than slow, and it is worth naming: a Python implementation declares `mcp>=1.2` and imports `mcp.server.fastmcp`, which mcp 2.0 removed. It was correct when written and does not start today against an unpinned resolve. Open-ended dependency constraints make an archive perishable — the probe now retries with a capped major version to recover the measurement.

### Dedup: the requirement nobody wrote down

The five brazil match files overlap on purpose, so the same fixture appears in two or three of them. **23,954 is exactly the sum of the files** — that number means no deduplication at all, and the run reporting it double-counts: its own handshake answered *"Corinthians 2022 home: 44 matches"* where the spec's worked example says 19.

One Go run (Opus 5 at `effort=low`) loaded **16,947** and is the correct one. It canonicalises competition names across files and merges fixtures within a one-day window, because "one source stores the local kick-off and another the UTC date". It is externally verifiable: it reports **8,404** Série A matches for 2003–2023 against **8,406** expected from real season sizes, and its own `dataset_info` tool reports no load failures.

Both scored 12/12. Deduplication is an *implicit* part of the task — you cannot compute a correct 2019 table without it — and the pinned checklist never asks, because it tests whether a capability exists and not whether its answers are right.

**How often do implementations get this right?** 22 of the 53 servers announce their load in a start-up banner, and the answer is cleanly bimodal — no middle ground at all:

<!-- GEN:dedup-table -->
| | n | matches loaded |
|---|---:|---|
| reconciled | 18 | 16,731 – 17,052 |
| not reconciled | 4 | 23,854 – 23,954 (file sum: 23,954) |
<!-- /GEN:dedup-table -->

<!-- GEN:dedup-summary -->
So **4 of 22 measurable runs double-count the overlapping fixtures**, and the rest land in a tight band around 16.8k despite reconciling independently, in different languages, with different keys. That agreement across implementations is itself evidence the figure is right.

It also lets the source-reading classifier used later in this post be checked: its labels agree with the measured counts on **19 of 22 runs (86%)**. Good enough to report distributions from, not good enough to hang a causal claim on — which is exactly what happened to the deduplication row in the per-request table.
<!-- /GEN:dedup-summary -->

**Do not rank on the row count alone, in either direction.** An early version of the reference script keyed only on date and team names, and on that basis the *correct* Go implementation looked like a loader that had lost 17% of the corpus. A low count can be careful merging or a broken loader, and the two are indistinguishable without the dedup key that produced them.

The right test is a golden answer rather than a row count: 2019 Série A is a 20-team double round-robin, so **every club played exactly 38** and Flamengo took the title on 90 points. `played == 38` means merged, `~76` means double-counted, fewer means data dropped. That probe is written (`scripts/brazil_dedup_verdict.py`) but has not yet produced verdicts across the full set — it is slow against implementations that never answer, and the run was stopped. Scores are deliberately *not* adjusted by it; the point is to learn how often implementations get this right, which is the evidence for whether the checklist should test correctness at all.

## How differently the same task got built

<!-- GEN:lazy-eager-intro -->
Every run in this section scored **12/12**. The checklist tests whether a capability exists, not how it was built — so the design decisions behind these programs are invisible in every number retort records. That is worth looking at directly, because two runs of the same model at different thinking levels produced programs 29× apart in start-up that disagreed about whether the data needed deduplicating at all.
<!-- /GEN:lazy-eager-intro -->

So all 53 archived brazil implementations were classified by reading their source along six axes: storage, loading strategy, indexing, deduplication, MCP SDK versus hand-rolled protocol, and layout ([`scripts/implementation_survey.py`](scripts/implementation_survey.py)). These are **heuristics over source text** — evidence, not proof. Read the distributions, not any single run's label.

### Unanimity where variety was expected

**All 53 runs kept everything in memory.** Not one used SQLite, DuckDB, or any embedded database — in any of the 13 languages, from any of the three models. The task guide describes a "knowledge graph", and most runs did not build an explicit graph either: the graph is an index plus joins at query time. When the corpus is 42k rows of CSV, every model independently concluded that a database would be overhead. That is a strong prior, held unanimously, and it is the kind of agreement that only shows up when you look at the code rather than the score.

### Opus decides the same way at every thinking level; Terra's choices depend on it

The only cells with graded thinking levels are exp-55 (Python and Go, five levels, two models), so that is where model and effort separate cleanly:

| choice | model | low | medium | high | xhigh | max |
|---|---|---|---|---|---|---|
| **indexing** | opus-5 | index | index | index | index | index |
| | terra | index/scan | index/scan | index | index | index |
| **dedup** | opus-5 | date-window | key-set | key-set | key-set | key-set |
| | terra | key-set/**none** | key-set/**none** | date-window/**none** | date-window/key-set | key-set |
| **protocol** | opus-5 | hand/sdk | sdk | hand/sdk | sdk | hand/sdk |
| | terra | hand-rolled | hand-rolled | hand-rolled | hand/sdk | hand/sdk |

**Opus-5 never skipped deduplication at any thinking level, and always precomputed an index.** Terra reaches the same choices, but only as effort rises: it scans instead of indexing at low and medium, skips dedup entirely somewhere in low through high, and does not reach for the MCP SDK until xhigh. Across the corpus the indexing gap is stark — opus precomputed an index in **22 of 23** runs, terra in **11 of 21**.

The pattern extends to the all-language experiment, where terra ran at default effort: **it skipped deduplication in 10 of 11 runs.** Its one-in-eleven dedup rate at default effort against zero skips for opus at any level is the single largest behavioural difference found between these models.

**Caveat, and it is a real one:** non-default thinking levels exist only in exp-55 (Python and Go), while `default` is exp-56 (all 13 languages). Any aggregate table of "choice by effort" therefore mixes effort with language and experiment. The decomposition above avoids that by staying inside one experiment, at the cost of **n = 2 per cell**. Treat the direction as the finding and the magnitude as provisional.

### The design choices are invisible at start-up and dominate per-request

Whether these decisions show up in the milliseconds depends entirely on which millisecond you look at:

<!-- GEN:design-choice-table -->
| choice | n | median time to first answer | median per-request |
|---|---:|---:|---:|
| dedup: date-window | 14 | 392 ms | 2.247 ms |
| dedup: key-set | 26 | 529 ms | 1.365 ms |
| dedup: none | 13 | 443 ms | 64.113 ms |
| indexing: precomputed | 38 | 476 ms | 1.135 ms |
| indexing: scan | 15 | 481 ms | 6.791 ms |
| protocol: SDK | 18 | 667 ms | 1.005 ms |
| protocol: hand-rolled | 35 | 444 ms | 5.568 ms |
<!-- /GEN:design-choice-table -->

In the first-answer column nothing separates: every gap is smaller than the within-language spread. In the per-request column the same source-text classifications separate by 5–47×.

<!-- GEN:dedup-contradiction -->
**But the deduplication row does not survive checking, and it is worth showing why rather than quietly dropping it.** 22 of the 53 servers announce how many matches they loaded in their own start-up banner, which is ground truth for whether they reconciled the files. Against that measured signal the direction reverses: the 18 runs that demonstrably reconciled have a per-request median of **0.442 ms**, and the 3 measurable runs that did not are **0.154 ms** — faster, not slower. The large figure in the table comes from source-text labels over all 53, and it does not hold where the truth is observable. Fewer rows to scan is a real effect and it is small; whatever those runs are paying for, it is not the row count.
<!-- /GEN:dedup-contradiction -->

So: indexing survives, protocol and dedup do not. The honest summary is that one design axis tracks per-request cost and the others are confounded with model and language — C, C++ and Objective-C are hand-rolled in every run, TypeScript uses the SDK in every run, and the SDK runs are largely Opus's, which indexed.

The finding that survives all of it: these are 53 implementations of one specification, all of which passed, and they disagree about storage layout, when to load, whether to index, and whether the data needs reconciling at all. A pass-proportion sees none of it, and neither does start-up time.

## The `python` vs `python3` stumble — found here, since fixed

All three record holders — two different vendors, three different models — ran `python`, got `command not found`, and retried with `python3`. Each paid a step for it.

That is a property of *this machine* (macOS ships `python3` only) being charged to the model as agent work. Writing this page is what made it visible, because it is the one place three runs sit side by side.

Pulling the thread found two bigger problems behind it. **`pip install` was a coin flip:** against a Homebrew interpreter it fails with `externally-managed-environment`, so whether an agent could install a dependency at all came down to whether it happened to build a venv first — some did (Fable 5 above), some wrote stdlib-only code instead (Terra above). That is a difference in the *stack*, silently attributed to the model. And **the scorer built a different interpreter than the agent's**: it reuses a venv if the agent shipped one, otherwise it creates a throwaway — so a suite could be written against one interpreter and graded on another.

Retort now provisions a venv into every python workspace before the agent starts, with `python`, `pip` and pytest already on PATH, and the scorer reuses that same venv. Provisioning happens outside the timed window, so this removes a turn without adding time. Python runs from before and after this change are **not turn-count comparable** — it is logged in [experiments-blog.md](experiments-blog.md) with the other harness changes that moved numbers.

The general lesson is the one this project keeps relearning: a benchmark number always includes some of the bench.
