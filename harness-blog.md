# The Stack Under the Model: oMLX, llama.cpp, Hermes, and Why There Are So Many

*Published 2026-07-22 · updated 2026-12-25 — Adrian Cockcroft*

Most benchmarks answer "which *model* is best?" Retort insists that's the wrong unit. A coding result is produced by a whole **stack** — and the model is only one layer of it:

> **language × model × weights-format × serving engine × agent/harness × context engine × sampling × prompt**

Change any layer and the numbers move. TypeScript went from failing to passing every run on the local 80B (0.83 at half credit — one pass needed a second attempt) by raising *one context-engine knob* — same model, same weights. So before the results make sense, you need a map of the layers. This post is that map: what each piece is, where it came from, what competes with what, how they stack, and why the zoo is so crowded. Then it explains the **metaharness** — the part of Retort that turns the harness *itself* into a variable you can measure.

If you've seen `oMLX`, `llama.cpp`, `Hermes`, `GGUF`, `omp`, `lcm`, `OpenRouter` or `MetaHarness` fly past in the other blogs and nodded along without quite knowing what they are, start here.

---

## The stack, top to bottom

Read this from the bottom up — each layer sits on the one below it:

```
┌─────────────────────────────────────────────────────────────┐
│  MODEL SELECTION        OpenRouter (plumbing) · routers ·     │  ← which model runs,
│                         metaharnesses  (often skipped)        │    and who decides
├─────────────────────────────────────────────────────────────┤
│  PROMPT / METHODOLOGY   "write tests first" · BDD · terse    │  ← how you ask
├─────────────────────────────────────────────────────────────┤
│  AGENT / HARNESS        claude-code · Hermes · gemini · omp   │  ← the ReAct loop:
│                         opencode                             │    read → edit → run → repeat
├─────────────────────────────────────────────────────────────┤
│  CONTEXT ENGINE         lcm (compaction) · sampling knobs     │  ← what the model "sees"
├─────────────────────────────────────────────────────────────┤
│  SERVING ENGINE         oMLX · llama.cpp · Ollama · cloud API │  ← turns weights into tokens
├─────────────────────────────────────────────────────────────┤
│  WEIGHTS + FORMAT       safetensors · GGUF · MLX  (a model    │  ← the numbers on disk
│                         at some quantization, e.g. 4-bit)     │
├─────────────────────────────────────────────────────────────┤
│  HARDWARE               Apple Silicon · NVIDIA · a cloud GPU  │  ← what runs the math
└─────────────────────────────────────────────────────────────┘
```

"Which model is best" only asks about one band in the middle. Retort measures the column. The rest of this post walks the layers where the confusing names live — **weights, serving, agent, context**, and the model-selection layer above them all — and then the metaharness, which makes the *agent* layer a factor you can sweep.

---

## Layer 1: weights and their formats — safetensors, GGUF, MLX

A model is a big pile of numbers (weights). How those numbers are *stored on disk* is a surprising source of fragmentation, because the file format is tied to the engine that reads it.

- **safetensors** — the neutral, framework-agnostic format models are usually published in (it replaced the old, unsafe pickle format). Both of the local formats below are usually *converted from* safetensors.
- **GGUF** — the format used by **llama.cpp**. A single self-contained file that bundles the weights, the tokenizer, and metadata, at a chosen **quantization** (e.g. `Q4_K_M` ≈ 4-bit). Designed to run well on CPUs and non-CUDA GPUs.
- **MLX** — Apple's format, produced for **Apple's MLX framework**. MLX is Apple's array/ML library for Apple Silicon; it exploits the Mac's *unified memory* (CPU and GPU share the same RAM), which is why a 64 GB Mac can hold a 42 GB model that would otherwise need a datacenter GPU.

**Quantization** is the other axis here: the same model shipped at 4-bit is a quarter the size of 16-bit and runs far faster, at some accuracy cost. When you see `Qwen3-Coder-Next-4bit` (≈42 GB) that's "the 80B model, MLX format, 4-bit."

**Quantization *scheme* turns out to matter more than bit-count — and it decides something bit-count alone does not predict: whether an agentic loop terminates.** Six experiments on Qwen3-Coder-30B (exp-64–69) measured this directly. The plain `mlx-community` 4-bit build stalled in an unproductive tool-calling loop — circling until a 25-minute guard killed it — in **80% of runs**. The same model at the **same 4 bits and the same 16 GB**, quantized with **DWQ** (distilled quantization, which calibrates against the full-precision model rather than round-tripping), stalled in **0%** of 20 runs across four languages, and matched the 8-bit build's pass rate at half the memory. Raising bit-count helped too (6-bit: 1 stall in 10; 8-bit: 1 in 10), but DWQ showed the bits were never the variable — quantization *error* was. The 80B's ordinary 4-bit build corroborates it from the other side: across 131 archived runs it stalls at 0.04, because larger models quantize more gracefully and "4-bit" is a lower effective error there. The practical rule is per-build, not per-format or per-bit-width: **measure the stall rate**, which 10–20 runs will show at a 0.80-versus-0.00 resolution long before pass rates can separate. And note what standard quantization comparisons miss: perplexity and single-turn benchmarks track error, the right variable, but the failure it produces in agentic use is one a single-turn generation cannot exhibit at all.

Why two local formats (GGUF and MLX) for the same models? Because each is glued to a different engine, which is the next layer.

---

## Layer 2: the serving engine — oMLX vs llama.cpp vs Ollama vs the cloud

The serving engine is the program that loads the weights and turns your prompt into tokens, usually exposing an **OpenAI-compatible HTTP endpoint** (`POST /v1/chat/completions`) so anything that speaks that protocol can drive it. This is the layer with the most competitors, because it's where hardware, format, and performance all collide.

- **llama.cpp** — the foundational open-source local engine, written in C/C++ by Georgi Gerganov. It reads **GGUF**, runs on almost anything (CPU, CUDA, and Apple's **Metal** GPU API), and defined the format the rest of the ecosystem converged on. Most local tooling is either llama.cpp or a wrapper around it. Its server binary is `llama-server`; Retort's `llamacpp` backend drives it with `--jinja` so the model's own chat/tool template is applied.
- **Ollama** — a friendly daemon + model registry *built on top of* llama.cpp (`ollama run qwen`). It made local models one-command easy and is how most people first run one. Retort's earliest local attempt used it (see below) and moved on.
- **oMLX** — a local server for **MLX**-format models on Apple Silicon, OpenAI-compatible on `127.0.0.1:8080`. It's the MLX-world counterpart to llama.cpp: same job (weights → tokens over HTTP), different format and a Metal/MLX-native path tuned for Macs. Retort restarts it at each experiment boundary and records the *effective* settings in `provenance.json`.
- **cloud APIs** — for Opus, Gemini, GPT, etc. you don't run a serving engine at all; a provider runs it and you rent tokens. Same OpenAI-shaped protocol, so the layers above don't care whether the tokens came from your laptop or a datacenter.

**What competes with what:** llama.cpp (GGUF) and oMLX (MLX) are the two serious *local* engines, split mostly by format and hardware heritage — GGUF/llama.cpp is the cross-platform default, MLX/oMLX is the Apple-Silicon-native path. Ollama competes on *ease*, not capability (it *is* llama.cpp underneath). Retort now supports **both** local engines via a `serving.backend: omlx | llamacpp` switch, precisely because neither dominates: some models ship only as MLX, some only as GGUF, and some new architectures land in one engine months before the other. That "which engine has this architecture yet?" gap is a recurring reason a promising model can't be tested — it's a serving-layer problem, not a model one.

**The engine can be the whole result (exp-100, 2026-12-06).** Qwen4-35B-A3B on **oMLX 0.8.5** passed 3 of 13 routine languages, and every failure was the agent hitting Hermes' repetition guard: the model fell into a generation loop and the session was cut. On **llama.cpp 1.1.1** the same weights, the same Hermes and the same task passed **13 of 13**, with one loop in about 29 runs. The tell that it was the engine and not the model was the control arm: the Qwen3.6 35B, which had never looped in roughly 330 earlier runs on older oMLX or llama.cpp, looped too on 0.8.5. That release also introduced per-model sampling records, seeded from each model's own config (temperature 1.0), which silently override the server-wide settings retort writes. Nothing errored: the runs just produced worse numbers while the provenance reported the intended settings. Retort now pins sampling on the model record and refuses to run on a mismatch, and stays on oMLX 0.5.0rc1 for measurement until the loops are fixed upstream.

---

## Layer 3: the agent / harness — claude-code, Hermes, gemini, opencode, omp

A served model just answers messages. To *build software* it needs a loop that reads files, writes edits, runs the tests, reads the failures, and tries again — the **agentic loop** (often "ReAct": reason → act → observe, repeat). That loop is the **agent / harness**, and it's a real, swappable layer: the same model behaves differently under different harnesses because they differ in how they present tools, when they retry, and how they manage the conversation.

The harnesses Retort supports:

- **`claude-code`** — Anthropic's Claude CLI. Retort's default, and it doubles as the impartial **spec-gate judge** that grades every run (so an independent model scores all agents fairly, even non-Claude ones).
- **`gemini`** — Google's [Gemini CLI](https://github.com/google-gemini/gemini-cli), used for `gemini-*` models. The agent usually *follows from the model id*: list a Claude id and you get claude-code, a Gemini id and you get the Gemini CLI.
- **`Hermes`** — the harness Retort uses to drive **local** models (via oMLX). It's the featured local path: Hermes runs the ReAct loop and manages context (its context engine is `lcm`, below) while oMLX serves the tokens. *Note:* here "Hermes" is the **agent**, not a model — the model underneath is Qwen.
- **`opencode`** — another open agent harness Retort can drive.
- **`omp`** — [oh-my-pi](https://github.com/can1357/oh-my-pi), an early community-contributed local harness (it talked to **llama.cpp**, not Ollama). It's documented as a **legacy** path — the first, honest dead-end on a 24 GB Mac before the Hermes + oMLX stack became the featured one.

**Why the agent is its own layer (and its own zoo):** each vendor ships the harness tuned for its own model, and open harnesses exist to run *any* model. They genuinely differ — a weak model can pass under a forgiving harness and fail under a strict one — which is exactly why "which harness?" deserves measurement rather than assumption. That's what the metaharness (last section) is for.

**What the agent has loaded is part of the stack too — and now a deliberate factor.** Until 2026-09-29 the claude-code agent under test inherited whatever the machine's owner had installed: about 400 MCP tools, plugins with hooks, and personal instructions, in a first prompt up to 2.5× the size it needed. Measured head-to-head on Sonnet 5.5 (exp-78), that baggage cost **43% more tokens, 39% more money and 36% more wall-clock, for identical results**. The agent now runs isolated, with no host MCP servers, plugins, hooks or personal instructions, and every run carries a derived `agent_context` label so older numbers can be read for what they were. Experiment 83 then added one back *on purpose*: Dave Farley's ATDD course, packaged as a Claude Code plugin whose skill fetches the course lessons from an MCP server. Getting that right needed a probe — loading the plugin directory alone brings in its skills but silently drops the MCP server they depend on, so the skill would have run without its course. The prompt level now adds back exactly that plugin and the server its manifest declares, checks before the first run that the server answers at the paid tier, and records both in each run's provenance.

**Two more ways the harness, not the model, can decide a result — both caught on 2026-09-29 to 2026-10-18.** First, **processes the agent leaves behind**: an agent that starts a server in the background leaves it running when it exits, and ten such orphans were found, the oldest 68 days old, one burning CPU through every timing measurement in between. Retort now kills anything still running inside a finished playpen. Second, **tool releases that break before models do**: a new CLI that does not know a new model id may bill it at many times list price (Claude Code 2.1.287 billed Haiku 5.5 at ~40×), and a new agent release can ship broken (Hermes v0.22.2 imports a package it only installs on Python ≥ 3.14, so every tool call failed). Both look exactly like model results. A one-run smoke test before every grid is what catches them.

The same experiment turned up a scoring blind spot. Its acceptance tests build the real server and drive it as a separate process, which is the method's protocol-driver layer, and both Go's and Python's normal coverage only count code inside the test process. A passing Go suite therefore scored 0% and was failed as "tests did not run", and the Python suites read about a third low: the harness was biased against the very method under test. Go and Python coverage now also count the server process the tests start, and the method's conformance is graded by the course's own review skill rather than by a rubric of ours.

**And the scorer can misread where the tests live (2026-11-08).** GPT-6.1 Terra wrote C# with the app's `Books.csproj` at the root and the tests in `tests/Books.Tests.csproj`. The scorer treated one root project as the obvious entry point and ran `dotnet test` on the app, which has no tests, so a fully passing suite scored "tests did not run". `retort diagnose` named it at once ("tests pass (100%) but the coverage tool measured 0"). The fix runs the nested test project whenever the root project is not itself a test project. Scanning the archive for the same layout recovered one of Haiku 5.5's C# runs as well (#65). A Python run failed the same way live and recovered on rescore. The likely cause, an agent-left venv given pytest but not the project's requirements, is fixed but not confirmed (#64). Every one of these failures is a passing suite that scores as a model failure, which is why a surprising zero gets diagnosed before it is believed.

**And the triage tool can misread a test that isn't a test (2026-11-22).** In exp-98, GPT-6.2 Sol and GPT-6.2 Astra both wrote their hard-task C# tests as a hand-rolled checker inside the app, run with a `--test` flag, with no xUnit, NUnit or MSTest. Sol also hooked that checker into the build so that `dotnet test` exits 0. The scorer measured coverage 0 and failed both runs, which is correct: the spec requires tests that execute under the language's normal tooling. But `retort diagnose` saw `dotnet test` succeed, called both runs TOOLING, and promised that `rescore` would recover them. Rescoring left both failed. Diagnose had taken an exit code for a discovered test (#74). Until that is fixed, a TOOLING verdict on C# needs a test count behind it before it is believed. GPT-6.3 Astra repeated the pattern on both tasks in exp-115: a console program printing `PASS lifecycle`, hooked into `dotnet test` from the build. It had listed the local NuGet cache, which holds xUnit, before choosing not to use it. This time `retort diagnose` called it GENUINE, "no test framework", which is right.

**A slow model that was really a hung interpreter (2026-11-12).** Re-measuring Holo4, the TypeScript runs took 35–60 minutes where exp-91 took 3–9, which looked like a slower model or server. The llama.cpp log disagreed: the server was busy for only about 2,600 seconds of a three-hour grid. The transcripts showed `npm install` timing out again and again, with the agent polling "still installing." The cause was four layers down. npm's native-module builder (node-gyp) runs `python3`. On the agent's PATH that was a python.org install whose site-packages held a stale `.pth` pointing into `~/Documents`, and after a macOS upgrade every read in `~/Documents` blocked. So Python hung before running a line, and so did every install that compiled SQLite bindings. Two of the three runs still passed, slowly, which is what made it dangerous: the result looked plausible. Retort now checks that every `python3` on the agent's PATH starts, before each run, and fails the run in seconds as a harness fault if one doesn't (#70). The same grid exposed a new Hermes behaviour: from v0.23.0 the agent's turn runs in a background gateway, so killing a timed-out run leaves the agent working. One kept going for 66 minutes, through the next run, holding the server's only slot. Retort now stops the gateway after every run, killed or not (#66–#69). The same release also changed **which toolchain the agent sees**: Hermes v0.23.0 builds its terminal from a login shell, which on macOS puts `/usr/local/bin` first, so the agent used Node 22 while retort's scorer used Node 26. The agent built a native SQLite module, watched 13 of 13 tests pass, and the scorer, unable to load that module under a different Node, recorded "tests did not run." Even `retort diagnose` called it genuine, because diagnose re-tests with the scorer's toolchain too. Retort now hands Hermes its own PATH through a file the agent's shell sources, and probes that the agent resolves the same `node` (#71). The rule this adds: **the agent and the scorer must run the same toolchain**, and a harness upgrade can break that silently.

---

## Layer 4: the context engine and sampling — the knobs that quietly decide everything

Two smaller layers sit between the agent and the model, and they've caused more wrong conclusions in this project than any model choice.

- **The context engine (`lcm`)** decides *what the model actually sees*. An agentic coding session quickly grows past the model's context window, so the engine **compacts** older turns to make room. Hermes's engine is `lcm`, and its key knob is `context_threshold` — the fraction of the window at which it compacts. At the default `0.35` it compacts at ~92K tokens and the 80B intermittently *stalls*; raised to `0.9` ("full context") the same model runs Python and Go at **1.00** and TypeScript at **0.83** (every run passed; one needed a second attempt). Same weights, same engine — a different threshold. This is the single clearest example of a non-model layer deciding the result.
- **Sampling** — `temperature`, `top_p`, `top_k`, `repetition_penalty`: how randomly the next token is picked. Retort learned the hard way that the oMLX *default* `temperature = 1.0` roughly halved local reliability, and that a `repetition_penalty ≠ 1.0` (even a value a model's own card recommends) can derail the multi-turn tool loop into stalls. These are recorded per run and held fixed on purpose.

- **Thinking level** — how much reasoning the model does *before* it acts. Claude Code exposes it as `--effort low|medium|high|xhigh|max` (`xhigh` went unmeasured until exp-55 because retort's own level list stopped at `max`), and Retort carries it as an `effort` factor. Raising Opus 4.8 from `default` to `max` on a fixed task costs about **1.4× the agentic turns and 2× the tokens** — a real lever, though a first single-run measurement suggested a far larger one (2× turns, 5× tokens) and **failed to replicate**: two runs of that identical cell came out 33 turns and 14. Treat single runs of an agentic cell as noisy. Notably, reliability did **not** move at all — every effort level scored 1.00 on the routine task, so on easy work the knob buys cost, not correctness. **Four later sweeps (exp-49, 55, 65, 74) all reproduced that**, and Opus 5.5's full ladder puts a number on the waste: 36 runs, all 1.00, spanning **27× in cost and 58× in wall-clock** from `low` to `max`.

  Every result published before this factor existed ran at whatever the CLI chose — which, measured, is **not** any of the named levels. That is why `default` is kept as an explicit level rather than folded into `medium`: it is the historical baseline, and mislabelling it would silently rewrite the back catalogue.

The lesson threaded through the whole project: **a set-but-unverified knob in one of these quiet layers produces confident, wrong results.** Retort's provenance records the *effective* value of each, because the config file's value and the value the model actually ran at have diverged more than once. The corollary is that a knob nobody *records* is worse still — thinking level was an uncontrolled variable across every experiment here until it was made a factor, and [versions-blog.md](versions-blog.md) now says so in place of the conclusion it had drawn without it.

**A context meter that read nothing for four months (found 2026-12-20).** Hermes streams nothing while it works and reports no per-call usage, so for local runs retort reads the context size from the serving engine's log. On oMLX that worked. On llama.cpp it looked for a line, `n_prompt_tokens`, that llama.cpp's current release never prints, so every llama.cpp run since exp-90 recorded no peak context, and nothing complained. The prompt size is now worked out per call from what llama.cpp does log: the context at the end of the call minus the tokens it generated. Hermes runs also record their mean prompt per call, how many times `lcm` compacted, and, on llama.cpp, how the model's time split between reading the prompt and generating. Backfilled across 335 archived Hermes runs, it shows Muse Glimmer 1.5 (exp-116) peaked at 96K tokens of a 262K window and never compacted, and that it spent 80% of its time generating and 13% reading. So it is slow because it writes long replies at 16 tokens a second, not because it rereads a growing context.

**A major Hermes upgrade, gated by one cell (2026-12-20).** Hermes went from v0.23.0 to v1.0.8 between exp-116 and exp-117, thirty thousand commits. The rule is to run the latest versions, so it was upgraded, with the old environment kept for rollback, and one python cell had to pass before anything else ran. It passed in 724 seconds, with the effective context, sampling and compaction threshold all as configured, and its usage file in the format retort expects. Every second run that followed on the new Hermes was slower than its first run on the old one (10–55% over five languages), which a single run per version can't pin on either cause; the write-up records the upgrade beside the numbers rather than treating the runs as comparable. One run in exp-117 is a reminder of what the coverage gate does: an Elixir attempt whose agent reported 13 passing tests scored test coverage 0 at the gate, which zeroes every metric and triggers the self-repair retry. Re-tested afterwards, the same code passes 13/13 and scores 1.0. The cause was not reproduced, so the run stays a second-try pass at half credit.

**An edit tool that filled the context by itself (exp-118, 2026-12-21).** Hermes runs a lint after every file write or patch. For Rust that lint is `rustfmt --check` on the file, and Hermes passes its whole output back to the model, untruncated and with terminal colour codes. On the first local attempt at Rust on the hard task, the model's 964-line source file was not rustfmt-formatted, so every patch, even a ten-line one, came back with a 65–78K-character formatting diff of the entire file. Eight patches took the prompt from 46K to 251K tokens. The context engine then failed to compact for 14 calls while above its threshold, the second time that has happened, and the run died when a request exceeded the 262K window. The lint has no switch. It was in the previous Hermes release too, and nobody saw it, because routine Rust files are small. The run is recorded as a harness crash and kept out of the model's numbers. **Follow-up, exp-119 (2026-12-23):** the context engine did not compact because it protected the 32 newest messages whatever their size, and all eight giant results were among them. The engine's current release caps that protected tail by tokens and summarises in bounded chunks; a smoke test with four 80K-character tool outputs showed it compacting as intended. Then the upgrade nearly voided the re-run. The new plugin refuses a database file that other users can read, and its database had always been mode 0644. Hermes logged "context engine not found", switched to its built-in compressor and carried on, so the first two smoke tests measured neither version. retort now fails a Hermes run up front if the context engine would not load, and records the plugin's commit with every run. The Rust re-run passed in 48 minutes. The formatting diffs came back, but the run finished before the context reached the threshold.

**Watching for phone-home traffic (exp-118).** `scripts/netwatch.py` now runs beside a local experiment and records every internet socket held by the model server, the agent harness and every command the agent spawns, sampled every 2 seconds. In 3 hours and four hard-task runs, llama-server held 166 sockets, all on loopback, and Hermes 13, all on loopback. The only outbound connections came from `pip install` and `npm install`. The agent's session logs, which record every command the model asked for, show one more: a two-second `curl -I https://crates.io` reachability check, too short for the sampler to catch. That is why the logs are the other half of the check. **exp-119 (2026-12-23)** found one new connection: at startup the Hermes gateway (not the model server) made a single HTTPS connection to an address in Vercel's shared hosting range. None of the hostnames written in Hermes' code resolves to it; the Nous Research portal, which sits on that range, is a candidate. A second start made no lookups at all, so it is periodic, not per session. The model server still made no outbound connections. **exp-120/121 (2026-12-23), nine more runs:** the gateway connected out six times, five within 20 seconds of a run's start and once mid-run, always to Vercel addresses (76.76.21.x, 66.33.60.x, 216.150.1.x). Of the Nous hosts in Hermes' code, only `portal.nousresearch.com` lives on Vercel, and it resolves into those same ranges; the others sit on Cloudflare. The likely caller is Hermes' unauthenticated fetch of the portal's public "recommended models" list, which keeps a disk cache, and that would explain why not every start makes the call. This is inferred from the code and the addresses, not from a packet capture. It sends no credentials, and the model server, across 544 more sockets, still connected only to loopback.

---

## Above the model: picking which one runs — OpenRouter, routers, and metaharnesses

Every layer above assumes somebody already decided *which model runs*. That decision is itself a layer, and it has grown its own tooling — which is where `OpenRouter`, `ruvnet`'s **MetaHarness**, and the various "LLM routers" live. They are easy to lump together and they do quite different jobs, so it is worth separating the plumbing from the deciding.

### OpenRouter is plumbing, not judgement

**[OpenRouter](https://openrouter.ai)** is a single API endpoint in front of many providers. You send one request format and name a model — `deepseek-v4-pro`, `glm-5.2`, `opus-4.8`, `gpt-5.2` — and it forwards to whoever serves that model, handling the per-vendor auth, request shape and quirks for you. Three things follow from that, and they are the whole value proposition:

- **Swapping a model becomes a string change** rather than an integration. This is what makes a model *factor* practical at all — Retort's metaharness grid names its models as OpenRouter ids for exactly this reason.
- **Price and latency become comparable**, because they are quoted per model through one interface instead of buried in four vendors' dashboards.
- **Failover is somebody else's problem**: if a provider is down or rate-limiting, the request can go elsewhere without your code knowing.

What OpenRouter does **not** do is tell you which model your task needs. It makes switching cheap; it has no opinion about when to switch. That opinion is the next layer up, and it is where the interesting — and unmeasured — claims live.

### Routers and metaharnesses are the deciding layer

A **router** sits above the plumbing and picks per request. A **metaharness** goes further: it treats the entire orchestration strategy — how many attempts, in what structure, with what memory, escalating when — as the thing being chosen. `ruvnet`'s MetaHarness is the upstream project here — Retort's `retort_metaharness` side-branch composes with it, and its maintainer owns the routing schema discussed below. The premise these systems share is that once models are close in raw capability, the wrapper around them is the remaining variable worth optimising: hold the model fixed and evolve the harness instead.

The strategies in circulation are a short list, and each is a bet about where the win is:

| strategy | how it picks | what it is buying |
|---|---|---|
| **static** | you name the model | nothing — it is the control |
| **difficulty escalation** | a cheap model drafts; a frontier model takes over when a step looks hard or low-confidence | **cost** — frontier quality at cheap-model prices, *if* the hard-step detector is any good |
| **self-consistency-N** | sample N independent answers, judge-select or majority-vote | **accuracy**, at N× the tokens |
| **evolved genome** | an evolutionary loop tunes the prompt + tool policy | **fit to a task family**, at the cost of a training loop |
| **evidence-based** | look up what actually passed, for this language and task size, at what cost | **calibration** — it is the only one not guessing (Retort now runs this one: exp-99, below) |

Retort's own metaharness implements the first three directly: `routing: opus` and `escalate: <alias>` turn on difficulty-based escalation to a named OpenRouter model, and `self-consistency-N` runs N attempts and keeps the best. The two that need infrastructure Retort does not have locally — persistent copy-on-write memory and the evolutionary genome — **degrade to plain ReAct and say so in the result** rather than pretending.

### The part nobody measures: what the router routes *on*

Every strategy in that table except the last needs a **difficulty signal**, and that signal is almost always a proxy: prompt length, task category, a token-count heuristic, or the model's own self-reported confidence. Those are guesses about how hard a problem is, made before anyone has evidence about whether this stack can do it.

That is the gap Retort is shaped to fill, because measuring exactly this is the whole point of the project: it already knows which stack passes, per language, per task size, at what cost. Routing on that is routing on observed outcomes rather than on a guess about difficulty — and the plumbing to hand those measurements to a router is described in [the metaharness section below](#the-interesting-part-feeding-it-measured-results), including the honest status of what is and is not wired up.

The subtlety worth carrying into that section is what a router should do when the measurements say *nothing here works*. That is a third state, distinct from "this model is best" and from "we never tried" — and a router that collapses it into "fall back to the frontier model" has quietly turned an admission of ignorance into a spending decision.

---

## So why *are* there so many?

The zoo isn't accidental. Several independent forces each spawn alternatives:

| Force | What it splits | Example |
|---|---|---|
| **Hardware lineage** | serving engine + format | Apple-Silicon/unified-memory → MLX/oMLX; cross-platform/CUDA → GGUF/llama.cpp |
| **Format lock-in** | which engine can even load a model | a model published only as MLX can't run on llama.cpp, and vice-versa |
| **New architectures** | which engine supports them *first* | a brand-new model's arch may land in one engine months before the other — the usual reason a candidate is "blocked" |
| **Ease vs control** | wrapper vs raw engine | Ollama (easy) wraps llama.cpp (control); one command vs every flag |
| **Vendor vs open** | the agent/harness | claude-code/gemini ship per-vendor; Hermes/opencode/omp run *any* model |
| **Cost & privacy** | local vs cloud | a 64 GB Mac runs the 80B for \$0 and offline; the cloud rents frontier capability per token |
| **Quantization** | size vs accuracy | the same model at 4-bit / 6-bit / 8-bit trades RAM and speed against quality |

None of these layers *dominates*, so none of the others disappear. That's the whole reason Retort measures the stack instead of the model: the interesting question is usually "which *combination* is best for **my** language, task, and budget?" — and the answer moves as new engines, formats, and harnesses land.

**Where Retort's featured stacks sit today (2026-12-06):** the free local path is now **Qwen4-35B-A3B on llama.cpp, driven by Hermes with `lcm` at `context_threshold 0.9`, at its vendor's sampling (temperature 1.0)** on a 64 GB Mac. It clears all 13 routine languages and, for the first time locally, the hard task in python, go and typescript, but takes 30–80 minutes on the niche languages. MTP speculative decoding (exp-103, n=2) cut C, Clojure, Swift and Elixir to 21–25 minutes with every run passing, a serving-layer lever worth more than any sampling setting we tried. It does nothing on the hard task (exp-105a), where turns are bound by prompt processing at about 130K tokens of context. It is featured as its own stack. Since 2026-12-20 a second free stack sits beside it: **Muse Glimmer 1.5 30B**, on the same llama.cpp and Hermes setup at its own card's sampling, passed all 13 routine languages inside the 60-minute wall and the hard task in python, go and typescript (exp-116, one run each), at 10–30 minutes on the niche languages. The Qwen3-Coder-Next 80B and ThinkingCap 27B on oMLX remain the faster free picks for routine python/go and java. The cloud path is **Claude Haiku 5.5 at `low` via claude-code** for most languages on both tasks, with GPT-6.1/6.2 via Codex taking a few cells and **Opus 5.5 at `low`** as the cheapest stack that clears all 13 languages on both. [`optimal-blog.md`](optimal-blog.md) has the cell-by-cell answer, and a router can make it for you (below). Same protocol, different columns.

---

## The metaharness: making the harness *itself* a variable

Everything above treats the harness as a fixed choice per run. But the harness is a bundle of *strategies* — and those strategies plausibly move results as much as the model does. The **[`retort_metaharness`](retort_metaharness/)** layer (a documented, experimental side-branch) makes the **agentic-orchestration harness a first-class factor** you can sweep, so a statistical analysis can say *how much of any lift is the harness versus the raw model.*

It doesn't reinvent Retort — it composes the same design generator, ANOVA, and Pareto engine — but it adds three new factors on top of the usual language/model:

### `harness_config` — the orchestration strategy (the headline factor)

| level | what it does |
|---|---|
| **base-ReAct** | plain single-agent reason→act→observe loop. The control: no tricks. |
| **self-consistency-N** | sample **N** independent solutions and majority/judge-select the best. An *accuracy* lever that costs N× the tokens (default N=5). |
| **routed** | a **cheap** model drafts; a **frontier** model takes over only on low-confidence steps. A *cost* lever — aims for comparable reliability at lower \$. |
| **+agenticow-memory** | ReAct plus a copy-on-write memory that persists agent state across steps/replicates — tests whether memory changes the outcome. |
| **+darwin-evolved-genome** | ReAct driven by a harness "genome" (prompt + tool policy) tuned by an evolutionary loop — tests whether evolution moves the needle. |

### `scaffold` — the reasoning structure wrapped around each attempt

`none` · `plan-and-solve` (plan first, then execute) · `reflexion` (attempt, self-critique, retry).

### `model` — the raw model, spanning cheap→frontier

`deepseek-v4-pro` · `glm-5.2` · `opus-4.8` · `gpt-5.2`, reached through **OpenRouter** (a unified API that routes one request format to many providers), chosen to spread from cheap to frontier so the analysis can *separate* a model effect from a harness effect.

### What it would actually test

Because a fractional-factorial design crosses **all** of these at once (rather than changing one thing at a time), the ANOVA can attribute the variance in a metric to **model vs harness vs scaffold vs language + their interactions**, and report which effects are cleanly estimated versus confounded. Concretely, it answers questions the model-only grid structurally can't:

- *Of the lift from `+agenticow-memory`, how much is the memory branching versus just the underlying model being good?*
- *Does `routed` actually hold reliability while cutting cost — i.e., does it sit on the accuracy-vs-\$ Pareto front?*
- *Is `self-consistency-5` worth 5× the tokens, or a rounding error on a task the model already nails?*
- *Is a reasoning `scaffold` a real lever or a ritual — and does that depend on model strength?* (Retort already found the sibling result that **the prompt is a lever only in proportion to how weak the model is**; the metaharness generalizes that from *prompt* to *full orchestration*.)

### It runs on your own hardware now

The original caveat was that this was **cloud-only** — OpenRouter, metered, with the `self-consistency × frontier × replicates` corner getting expensive fast. That has changed. A **`--runner local`** backend composes Retort's own Hermes + oMLX pipeline in-process, so the harness factor can be screened **on-device for \$0**:

```bash
retort-metaharness run --runner local --stacks stacks.yaml --task rest-api-crud
```

It implements the orchestration levels it *can* locally — `base-ReAct` (one attempt), `self-consistency-N` (N attempts, keep the best), and `routed` (draft on the 35B, escalate to the 80B) — and the two that genuinely have no local equivalent, `+agenticow-memory` and `+darwin-evolved-genome`, **degrade to base-ReAct and say so in the result**. That last detail matters more than it sounds: a harness level that quietly behaved like another level would show up in the ANOVA as "orchestration doesn't matter," which is a false null — the most expensive kind of wrong answer.

The OpenRouter path is still there for the frontier models; it just isn't the only way in.

### The interesting part: feeding it *measured* results

Metaharness picks a model per problem. Today it picks using **language/task heuristics**. Retort's whole output is a measurement of exactly that — which stack actually passes, per language, per task size, at what cost. So the natural move is to hand metaharness the results instead of the heuristic:

```bash
retort report optimal --routing-json routing.json
```

That emits, for each language and each of the two task sizes, **the cheapest stack whose measured pass-proportion clears its bar** — or an explicit `null` where nothing measured qualifies (which is *not* the same as "unmeasured," and a consumer must not treat it as "use the default"). The intent is that metaharness routes on evidence, and that the adapter goes back upstream to the metaharness project rather than living here.

**Status, updated 2026-12-04: the feed has a consumer, and it works.** The routing decision is now made by ruvnet's own [`@metaharness/router`](https://www.npmjs.com/package/@metaharness/router), trained on `optimal.json` by the [`retort-route`](packages/retort-route/) package. retort runs whatever it picks. The package turns the feed into metaharness's training format, `metaharness-routing-dataset@1`. A language where a stack is *not* listed gets an explicit zero rather than a borrowed neighbour, which is how the "nothing here works" state survives the trip. A local `optimal.json` (your own machine's models, your own benchmarks) takes precedence over the published one, and several can be merged. Other repos can use the same package on their own.

**exp-99 tested it end to end.** The router chose a stack for each of the 13 languages on both tasks: a \$0 local Hermes model for routine python, go and java, and the cheapest cloud model at a measured thinking level everywhere else. **All 26 runs passed on the first attempt.** That cost \$0.72 for the routine benchmark and \$4.83 for the hard one, against \$6.26 and \$29.66 for Opus 5.5 at `low`, the cheapest single stack that also passes every language. Two thirds of the routine bill was one outlier, csharp. Leave it out and the routed stack was the cheapest that passed all 12 other languages, at \$0.23, 25% below even Haiku 5.5. The cost is wall-clock: the free local cells made the routine pass take 67 minutes against Opus's 22, because the router minimises dollars and nothing else. The full story, from how the router works to the routes it chose and why it sent two cells to the superseded GPT-5.6 Terra, is in [metaharness-blog.md](metaharness-blog.md).

**The second turn (exp-101, 2026-12-06)** put the loop to work. With Qwen4-35B-A3B's free local results in the feed, the router sent 12 of 13 routine languages to \$0 local models: 13/13 passed for \$0.02 instead of \$0.72, but in 6 hours instead of 67 minutes. On the hard task it trusted three one-run local passes. One timed out at 150 minutes, so the result was 12/13 at 3.5× the time for a 33-cent saving. A cost-only router needs evidence weighting and a time budget before it should trust a \$0 route on a slow model. Both now exist as opt-in filters (`--min-n`, `--max-minutes`). With `2` and `30`, exp-102 ran the routine benchmark 13/13 for \$0.25 in 131 minutes. Then a serving-layer change moved the routes: MTP speculative decoding brought four slow languages under the budget, and exp-104 passed 13/13 for \$0.08 in 207 minutes. The hard task did not follow (exp-105, 2026-12-08): with two runs of evidence and a 90-minute budget, three hard cells went local and the run scored 12/13 for \$4.23 in 356 minutes, no cheaper than fixed Haiku. Its one failure was a failure mode `retort diagnose` could not name at the time. Qwen4's reasoning used up the output-token limit on every continuation, Hermes printed "No visible answer was produced", and diagnose reported "failed (no recorded reason)". It now reads the agent's end-of-session message and names the stop, either an output-token limit or a repetition loop, with the API-call and output-token counts. It still classes the run as GENUINE: the agent ran and wrote code, and the stop says which limit to change. Details in [metaharness-blog.md](metaharness-blog.md).

This routes *before* each run, per (task, language), rather than as a `tooling: metaharness` level escalating inside a run. That form, and agreeing the dataset schema upstream ([ruvnet/metaharness#558](https://github.com/ruvnet/metaharness/issues/558)), are still open. The interface spec is in [`docs/metaharness.md`](docs/metaharness.md).

**Cold start: the ramp (2026-12-14).** Routing from `optimal.json` needs earlier results for the task. A new codebase has none. For that case retort now has `retort metaharness ramp`: run every cell on the cheapest stack of a ladder, rerun only the cells that failed on the next stronger stack, and stop at the first that passes. It is metaharness's own recommendation, escalating only what the cheaper tier failed and gating escalation on a pass/fail result rather than a predicted difficulty, applied across whole stacks rather than inside one agent loop. Each rung is an ordinary retort sub-experiment, so it gets the same gates and scoring as any run. The first ladder (exp-107) ran on the new design-docs task, from a free local model up to Opus 5.5, and nothing on it fully passed. Haiku 5.5 and Opus 5.5 both stopped one requirement short, on the same one, for \$1.57 and \$7.83 ([tasks](tasks-blog.md)). Read as a cold-start answer, that is still useful: the cheapest stack that gets as far as the most expensive one is Haiku, and the residual is one specific requirement, not general capability.

One more caveat worth keeping: the real orchestration logic for the *OpenRouter* path lives in an **external solver** the adapter shells out to. Without it that path runs a \$0 stub — which is deliberately labelled a fixture, not a benchmark, so nobody quotes its numbers as a model result.

### A tool for every agent, the same way: `tooling: ruvnet-brain` (2026-12-15)

Every agent runs isolated from the host, with no inherited MCP servers, plugins or instructions, because exp-78 showed what the owner's setup costs. Isolation also means a run cannot use a tool unless the experiment hands it one. The `tooling` factor now has a level that does exactly that: `ruvnet-brain` gives the agent one MCP server, a search tool over the RuvNet repositories. Each harness gets it its own way. Claude Code gets it through `--mcp-config`, still strict, with none of the plugin's hooks. Codex gets it through the run's otherwise-empty `CODEX_HOME`. Hermes gets it in its config, and it is removed again before any run that should not have it. Provenance records the server's plugin version and commit. The run classifier counts its calls as part of the experiment only for runs at that level, so older runs whose agents reached the same server by leaking it from the host still count as contaminated. Before the first experiment used it (exp-108), every stack on the ladder went through the real runner path with a lookup-only probe. Five of the six connected, searched, and wrote a grounded answer. The sixth, Hermes, was reported as a pass and was not: its MCP server never started (Hermes' package manager needs Python 3.11.4 or later and its venv had 3.11.0), and the searches in the brain's log belonged to other sessions, because that log is shared by every client on the machine. A smoke test has to count the agent's own calls, from its own transcript. The exp-109 smoke caught it; after Hermes' venv was rebuilt on Python 3.12 it searched successfully.

That smoke test found one more fault. `codex exec` waits forever on *"Reading additional input from stdin"* when its standard input is open but not a terminal. A probe launched from a background shell hung for five minutes with no output. Experiment runs had always been started with stdin closed, which is why it never showed. Agents now always get an empty stdin.

### Measurement fixes a new task turned up (2026-12-14)

The first runs of the design-docs task (exp-106 and the exp-107 ramp) exposed five harness defects. None changed a published route.

* **A second-try run recorded only the repair's spend.** When a run fails a gate, retort gives it one self-repair attempt, seeded with its own code. The repair's result is recorded, but so was only the repair's cost, time and turns. Opus 5.5's run was stored as \$0.76 and 18 turns. It had actually spent \$6.90 over 92 turns. Runs now record both attempts, with the first attempt's share kept separately. 166 older second-try runs were corrected from their archived agent logs, adding \$115 to the \$50 they had recorded. No route changed, but seven routed cells' costs rose, and some fixed-stack totals rose sharply (GPT-5.6 Terra's hard total nearly doubled).
* **A toolchain the language does not imply.** The task asks for a Lean model, and the machine had no Lean, so that requirement was out of reach for every stack, silently. Tasks can now declare their own toolchains. The preflight also checks that a toolchain actually works, not just that its binary is on the path: Lean's installer puts `lean` on the path before it can run anything.
* **`retort recover` marked spec failures as completed.** Its rescore step re-measures the mechanical scorers (build, tests, lint) and reclassified status from those alone, so any spec failure whose tests ran came back as "completed RECOVERED". It did this to exp-106's run and then to all five scored ramp rungs, at coverage from 0.46 to 0.97. Published pass rates were unaffected, because a pass is defined by coverage, not by status, but the status was wrong. Rescore now leaves a spec failure failed while its coverage is still short. It still recovers the case it exists for: runs whose tests never ran because of a tooling fault.
* **`retort aggregate` did not see the ramp.** Each rung is its own sub-experiment, one directory deeper than aggregate looked, so the ramp's runs were missing from the master results until the search was extended.
* **The local agent ran out of context while compaction sat idle.** Hermes' context engine compacted three times in the first two hours of the local rung, then not at all for the last hour, until the prompt reached 261,711 of 262,144 tokens and the agent exited. Its own token estimates look far smaller than the messages they describe, so it probably never saw the threshold crossed. Not yet fixed: the local rung is to be diagnosed and rerun, and until then its crash says nothing about the model.

---

### Staged development: `retort metaharness develop` (2026-12-16)

The ramp measures stacks. `develop` uses metaharness to build something: it splits a task into stages, each with its own requirements, and hands them to `@metaharness/router`'s escalation loop (ruvnet/metaharness#588). Each attempt is an ordinary `retort run` with one design row, plus two harness changes:

* **`--seed-from DIR` continues a build.** It copies the earlier stage's archived code into the new playpen and puts a short banner on TASK.md saying the work is a continuation. It differs from `--repair-from`, which tells the agent its earlier attempt failed. A stage prompt in the agent's own instructions names the requirements to do now.
* **Feedback and repair inside a climb.** Each attempt's prompt gets the distinct diagnoses of earlier failures at its stage, from this run and from memory. Unless `repair: false` is set, the attempt builds on the stage's best failed attempt so far and is shown that attempt's judge findings: evidence plus the judge's suggested fix. A crashed attempt is never a repair base. A pass on repaired work is recorded as `(repairing <rung>)`. Added after exp-109, where five Go rungs failed the same clause unaware of each other. Measured in exp-110: the Go stage fell from \$10.34 over seven attempts to \$0.47 over two. A repair win is published in `optimal.json` as its whole chain (`repair_chain`, cost and time summed), because the repairing attempt's own cost, two cents, is not reproducible without the work it repaired.
* **A stage verdict, not a coverage threshold.** A stage is met only if the judge's `findings.jsonl` lists none of its requirements as missing or partial. Partial counts as unmet, as it does in coverage.

Two consequences. Stage attempts are judged on the whole spec while asked for part of it, so their coverage reads like a failing whole-task run. `retort aggregate` therefore leaves `stages/` out of the master results, `--health` lists develop experiments separately, and their routes reach `optimal.json` from `develop.json`, each tagged with a scope and a source. And `retort recover` should not be run on a develop experiment: its re-judge step would rewrite the findings the router acted on.

Two more lessons from exp-114 (2026-12-19). **A stage's requirements must match what their checks verify.** R36's check needs a fixture to pass in both Rust and Go, but the stage plan gave it to the Rust stage alone, so the Rust judge marked it partial for a Go port that stage was told not to write, then passed it on repair with no Go code at all. Give a requirement to the stage where its whole check can be met; the task's README now says R36 goes to the Go stage. **A killed Hermes run left no transcript, and now it does.** Both local attempts hit the 90-minute hard wall and left empty stdout and no session file, because Hermes records the session id only in a usage file it writes when it finishes. Hermes' own session store still had both runs, keyed by their workspace directory, so the harness now looks them up that way when it kills a run and archives the session together with any sub-agent sessions. Recovered that way, the exp-114 transcripts replaced an inference with a count: each local attempt called `delegate_task` exactly once, and the sub-agent did most of the work. The Rust sub-agent finished ("all tests pass") 9 minutes before the wall killed its parent. The Lean sub-agent spent 55 minutes compiling small probe programs to check the Lean API before writing the model, and was killed before it started. The server log had already settled harness-versus-model: 161 of 180 minutes were spent generating, so the model was working, not stuck.

**A sleeping laptop is invisible in the results (exp-122, 2026-12-25).** The experiment machine is a laptop, and its lid was closed on battery for 14 hours of a develop run. A closed lid sleeps the Mac even with `caffeinate` running, so the run went on only during brief maintenance wake-ups. The local model's attempt died waiting 22 minutes for a server that was asleep, which reads as a model failure. A cloud attempt's 95 minutes of work took 11.7 hours, which its own report hid, because Claude Code's `duration_ms` comes from a clock that stops during sleep. Only the stream's timestamps and `pmset -g log` showed it. Long local runs now start only on mains power, hold `caffeinate -s` (a system-sleep assertion, honoured on mains only), and count the power log's sleep events inside the run window afterwards; any sleep makes the run's timings invalid. The power log back to 2026-12-18 shows one other lid-closed sleep, with nothing running.

Setting up exp-109 also exposed a false pass. The exp-108 smoke test passed Hermes with the knowledge-base tool, but Hermes' Python (3.11.0) was too old for its own MCP launcher, so no server ever started. The smoke had counted searches in the brain's shared ledger, which other sessions had made, and the grounded answer came from web search. Hermes now runs on Python 3.12.13 with the same packages, and the smoke counts the agent's own successful tool calls in its session log.

## Takeaway

There are "so many" harnesses and engines because at least six independent forces — hardware, format, new architectures, ease-vs-control, vendor-vs-open, and cost-vs-privacy — each keep their own alternatives alive, and no layer has a winner that retires the others. The practical consequence is the thesis of this whole repo: **don't benchmark the model, benchmark the stack.** The model is one band in a tall column, and the quiet layers under and around it — the serving engine, the context threshold, the sampling defaults, and the orchestration strategy — routinely decide the result. The metaharness is Retort turning the last of those, the orchestration layer, from an assumption into a measurement.
