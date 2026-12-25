# Stop Choosing a Model: a Router Picked One per Language and Passed 26 of 26 for a Ninth of the Price

*Published 2026-12-04 · updated 2026-12-25 — Adrian Cockcroft*

Every new model release asks the same question: which one should I use? I've spent months answering it with [retort](https://github.com/adrianco/retort), a benchmark that measures whole coding *stacks* (model × thinking level × agent × serving layer) by how often an unattended run completely implements a spec, in thirteen programming languages. The answer it keeps giving is that there isn't one best model. The cheapest stack that reliably works is different for Rust than for C#, different for a routine REST API than for a twelve-capability MCP server, and sometimes it's a free model running on my laptop.

So I stopped picking. I handed the decision to a router, let it choose a stack for every language, and measured what happened. **All 26 runs passed on the first attempt** (13 languages × 2 benchmarks), for **\$0.72** on the routine benchmark and **\$4.83** on the hard one. The cheapest single model that also passes every language, Claude Opus 5.5 at low effort, costs **\$6.26** and **\$29.66** to do the same work. That's about **a ninth and a sixth** of the price. Against Fable 5.2 it's **1/17 and 1/15**.

**Update 2026-12-07: three more turns of the loop brought the routine benchmark down to \$0.08.** Every routed run goes back into the data the router trains on, so I ran it again. Each time, a free local model on my Mac took over more languages from the cloud. First a new local model, Qwen4-35B-A3B, made the routine benchmark nearly free (\$0.02) but slow (6 hours). Then a budget of at least two runs of evidence and at most 30 minutes per language brought it back to \$0.25 and 131 minutes. Then serving the local model with MTP speculative decoding made it fast enough to come in under that budget: **13/13 for \$0.08 in 207 minutes**, with 10 of 13 languages free. That is 1/78 of the fixed Opus 5.5 price for the same result. **The hard benchmark did not follow (exp-105, 2026-12-08).** With the same evidence rule and a 90-minute budget, the router sent three hard languages to the free model. It passed 12/13 for \$4.23 in 356 minutes, which is no cheaper than running Haiku 5.5 on everything (12/13, \$4.30, 104 minutes). On hard work the free model saves at most about a dollar and costs hours, and two runs of evidence are not enough to trust it.

This post explains how the router works, what it chose, how the routes moved over four turns, and where the result is weaker than the headline.

## The router: ruvnet's metaharness

[MetaHarness](https://github.com/ruvnet/metaharness) is ruvnet's project for building agent harnesses. One of its packages, [`@metaharness/router`](https://www.npmjs.com/package/@metaharness/router), does exactly one thing: given a set of candidate models, each with a price and some labelled examples of how well it did on past queries, it sends a new query to the **cheapest candidate predicted to be good enough**. It predicts each candidate's quality by k-nearest-neighbours over that candidate's examples, then picks the cheapest one that clears a quality bar you set. It has no dependencies, no model files and makes no network calls. You bring the vectors and the labels.

The idea comes from ruvnet's own benchmark work, which found that wrapping a strong model in more structure didn't buy quality, but routing each query to the right, cheapest model was a measurable win. The project's design notes say as much. One proposes swapping a hard-wired model for a `Router` call "trained on real outcome labels". Another, in ruvnet's Ruflo project, admits its own router's seed data is **hand-coded rather than measured**.

That's the gap retort fills. Measured outcome labels for coding work are exactly what it produces.

## How it works

```
retort runs experiments ──► master.db (every run, every language, every stack)
        ▲                          │
        │                          ▼
        │            retort report optimal --routing-json
        │                          │
        │                          ▼
        │                    optimal.json  ◄── or YOUR local optimal.json
        │                          │
        │                          ▼
        │            retort-route: translate to metaharness's
        │            training format (metaharness-routing-dataset@1)
        │                          │
        │                          ▼
        │            @metaharness/router picks a stack per language
        │                          │
        └──── retort runs the routed design ◄──┘
```

[`optimal.json`](https://github.com/adrianco/retort/blob/main/optimal.json) is retort's published routing feed. For every task and language it lists the cheapest cloud stack and the cheapest local stack that have been measured to pass, with the pass rate, the number of runs behind it, and the mean cost per run. A small package, [`retort-route`](https://github.com/adrianco/retort/tree/main/packages/retort-route), turns that file into metaharness's own training format and asks the router:

- **Candidates** are every (model, thinking level) pair the feed routes to, so the router picks the thinking level too. Claude Haiku 5.5 at `low` and at `high` are different candidates with different prices.
- **Each language is a training row**, embedded as a one-hot vector, with each candidate's measured pass rate as its label. With k=1, the language's own measured result decides.
- **A missing result is an explicit zero.** The feed only lists stacks that cleared the bar, so "not listed" means "not shown to work". Without the zero, k-NN would borrow a neighbouring language's result and could route an untested model into a language it has never been tried in.
- **Price is mean cost per run.** Local models served on my 64 GB Mac cost \$0, so they win every language where they're proven. The router takes one price per model, so there's one router per benchmark.
- **The bar is 1.00.** Only a stack that fully passed every measured run qualifies.

Two design choices matter beyond retort. **Nothing measured is hard-wired:** regenerate `optimal.json` and the routes follow. And **a local `optimal.json` wins**: if you've run retort on your own machine, your file describes your own local models and your own benchmarks, which the published one can't. Several feeds can also be merged, so your local results and the published frontier results route together.

## The experiment

Experiment 99 asked the router to route every language of both of retort's benchmarks: a routine REST API (`rest-api-crud`) and a hard twelve-capability MCP server (`brazil-soccer-mcp`). It was trained on `optimal.json` as published that morning (1,819 runs behind it). retort then ran each routed cell once, with the same harness, judge and pass gate as every other experiment. Here's what it chose, and what each run did:

| language | routine: routed to | pass | \$ | min | hard: routed to | pass | \$ | min |
|---|---|---:|---:|---:|---|---:|---:|---:|
| c | GPT-6.1 Terra `low` | 1.00 | 0.044 | 2.2 | GPT-6.2 Sol `low` | 1.00 | 0.468 | 8.4 |
| clojure | Haiku 5.5 `low` | 1.00 | 0.017 | 1.7 | Haiku 5.5 `low` | 1.00 | 0.366 | 7.2 |
| cpp | Haiku 5.5 `low` | 1.00 | 0.018 | 1.3 | Haiku 5.5 `low` | 1.00 | 0.634 | 10.1 |
| csharp | GPT-5.6 Terra `default` | 1.00 | 0.485 | 7.1 | Haiku 5.5 `low` | 1.00 | 0.161 | 5.2 |
| elixir | Haiku 5.5 `low` | 1.00 | 0.024 | 2.1 | GPT-6.2 Sol `low` | 1.00 | 0.402 | 8.1 |
| erlang | Haiku 5.5 `low` | 1.00 | 0.028 | 2.3 | Haiku 5.5 `low` | 1.00 | 0.925 | 24.5 |
| go | Qwen3-Coder-Next 80B (local) | 1.00 | 0 | 11.6 | GPT-5.6 Terra `low` | 1.00 | 0.405 | 4.6 |
| java | ThinkingCap 27B (local) | 1.00 | 0 | 27.7 | Haiku 5.5 `low` | 1.00 | 0.154 | 5.2 |
| objc | GPT-6.1 Terra `low` | 1.00 | 0.050 | 2.5 | Haiku 5.5 `low` | 1.00 | 0.155 | 5.3 |
| python | Qwen3-Coder-Next 80B (local) | 1.00 | 0 | 4.2 | Haiku 5.5 `low` | 1.00 | 0.307 | 7.2 |
| rust | Haiku 5.5 `low` | 1.00 | 0.020 | 1.5 | Haiku 5.5 `low` | 1.00 | 0.489 | 8.8 |
| swift | Haiku 5.5 `low` | 1.00 | 0.019 | 2.2 | Haiku 5.5 `low` | 1.00 | 0.310 | 7.4 |
| typescript | Haiku 5.5 `low` | 1.00 | 0.012 | 0.7 | Haiku 5.5 `low` | 1.00 | 0.060 | 4.0 |

Three languages went to free local models (Qwen3-Coder-Next 80B and ThinkingCap 27B, served by oMLX and driven by the Hermes agent). The rest went to the cheapest cloud model that had passed there, nearly always at `low` effort. No local model clears the hard benchmark in any language, so that half is all cloud.

**Why two versions of GPT Terra?** The router sent two cells to GPT-5.6 Terra even though GPT-6.1 Terra has replaced it. That's the data talking, not a mistake. On routine C#, 5.6 Terra passed its one run, while 6.1 Terra scored 0.67: two of its three passes needed a second attempt, which retort counts as half credit, because the metric is "did one unattended run work". On hard Go, 5.6 Terra passed, and 6.1 Terra has never been run on the hard benchmark. Removing the old model by hand would mean overriding the measurements the router exists to follow. The right fix is to measure 6.1 Terra in those two cells.

## The results

What does it cost to run each benchmark once in every language? Every fixed cloud model and thinking level that has been measured in all thirteen languages, against the routed stack:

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

**On both benchmarks the routed stack is the only entry that passes every language for less than Opus 5.5.** The cheaper fixed stacks each miss at least one language. Haiku 5.5 at `low` is the interesting one: it's cheaper than the routed stack overall, but it misses routine C# (0.83) and hard C (0.67). The routed stack pays about \$0.40 and \$0.55 more to cover exactly those two cells. That's the router doing its job: you pay for a stronger model only where the cheap one has been seen to fail.

**One language drove most of the routine bill.** C# is the only routine language no cheap stack clears unattended, so the router had to send it to GPT-5.6 Terra, which cost \$0.49 of the \$0.72 total. Take C# out (the third table) and the routed stack is the **cheapest stack that passes all twelve remaining languages: \$0.23**, 25% less than Haiku 5.5, 1/25 of Opus 5.5 and 1/49 of Fable 5.2. The saving over Haiku comes entirely from the three free local cells.

## What it costs you instead of money

**Time.** The router minimises dollars and nothing else. The three free local cells took 44 of the routine benchmark's 67 minutes; ThinkingCap spent 27.7 minutes on Java that Haiku does in about two. Opus 5.5 runs the same benchmark in 22 minutes. If wall-clock matters, `--cloud-only` drops the local candidates.

**Prediction error.** The router's prices are means over few runs, so the realised bill came in higher than predicted: \$0.72 against \$0.49 routine, and \$4.83 against \$4.15 hard. Most of the gap is two cells. C# on GPT-5.6 Terra cost \$0.49 against its one-run price of \$0.26. A Haiku Erlang run on the hard benchmark wandered for 24.5 minutes and 10.5 million tokens, costing \$0.93 against a three-run mean of \$0.54. The routed results are also one run per language, while the fixed stacks are means over more runs. Treat the 25% margin over Haiku as indicative. The 6×–49× margins over the frontier models are not in doubt.

**One price per model.** The router takes a single price for each candidate, its mean across the benchmark, so a model that's cheap on average can beat one that's cheaper in a particular language. It didn't happen this time, and the receipt retort writes would show it if it did. I've asked ruvnet about per-example costs.

## The loop closes

The routed runs are ordinary retort runs, so they flow back into `optimal.json`. Two routes moved on the next regeneration. Routine Objective-C moved from GPT-6.1 Terra to Haiku 5.5, because Terra's new run was dearer. Hard Erlang moved from Haiku to GPT-6.2 Sol, because that expensive Haiku run raised Haiku's average there. The Sol route rests on a single run, which is exactly the kind of decision the router should be cautious about. The next routed experiment will act on both changes. That's the point of the loop: more measurements make the routes better, and every routed run is another measurement.

## Update 2026-12-06: the second turn of the loop

The "what's next" below came true faster than expected. Qwen4-35B-A3B, run free on the same Mac (on llama.cpp; the newest oMLX made it loop), passed **all 13 routine languages** and, for the first time for any local model, the hard task in python, go and typescript. Those results went into `optimal.json`, the router was retrained on it unchanged, and it now sent **12 of the 13 routine languages to a \$0 local model**. Experiment 101 ran that routing on both benchmarks. The tables above now carry both turns (exp-99 and exp-101).

| metaharness-routed | turn 1 (exp-99) | turn 2 (exp-101) |
|---|---|---|
| routine, 13 languages | 13/13, \$0.72, 67 min | **13/13, \$0.02, 361 min** |
| hard, 13 languages | 13/13, \$4.83, 106 min | 12/13, \$4.50, 371 min |

**A third run: give the router a budget (exp-102, 2026-12-07).** Two opt-in filters fixed what turn 2 exposed. `--min-n 2` won't trust a candidate measured fewer than twice in a cell, and `--max-minutes 30` drops one whose mean time in the cell is over 30 minutes. `optimal.json` now lists every qualifying candidate per cell, not just the cheapest, so the router has something to fall back to. On the routine benchmark it sent 6 languages to the free local models and 7 to Haiku. Result: **13/13, \$0.25, 131 minutes**. That is a third of turn 1's dollars and a third of turn 2's time. It ran about 30% over the replay's 102-minute estimate, because a budget on cell *means* cannot stop a slow single run (C++ took 34 minutes, Objective-C 32.5). The router now exposes the trade, and you pick the point on it.

| routine, metaharness-routed | cost | wall-clock |
|---|---|---|
| cheapest only, before the free model (exp-99) | \$0.72 | 67 min |
| cheapest only, free model in the feed (exp-101) | \$0.02 | 361 min |
| `--min-n 2 --max-minutes 30` (exp-102) | \$0.25 | 131 min |
| same budget, Qwen4 + MTP in the feed (exp-104) | \$0.08 | 207 min |

**A fourth run: make the free model faster, then route again (exp-104, 2026-12-07).** Under the budget, C, Clojure, Swift and Elixir went to Haiku only because Qwen4 took 34–47 minutes on them. Serving the same model with MTP speculative decoding, using the official draft head and llama.cpp's `--spec-type draft-mtp`, cut those runs to 21–25 minutes over two runs each (exp-103). The same 30-minute budget then routes all four back to \$0. Ten languages ran locally and three on Haiku (Erlang, Java, Rust). Result: **13/13, \$0.08, 207 minutes**, against a prediction of \$0.08 and 189. The four MTP cells came in at 14–29 minutes. The 9% overrun is one C# run on plain Qwen4 that took 47 minutes against a 17-minute average. That is the same limit as exp-102: a budget on cell *means* cannot cap one slow run. The router did nothing new here. A faster serving layer changed the data it trains on, and the routes moved by themselves.

**On routine work the loop did what the router is built to do:** the same 13/13, for **1/45 of the dollars**. The only paid cell left was Rust on Haiku, at under two cents. The price is time: **5.4× the wall-clock**, because the free model takes 30–55 minutes on C, Clojure, Swift, Elixir and Erlang, where Haiku takes two. If your work is batch and your Mac is idle, that is a free benchmark. If you are waiting on it, it is not.

**On the hard task it did not pay.** The router sent three hard cells to the local model on the strength of one passing run each. One passed again in 24 minutes, one passed but took 110, and Python ran for 150 minutes and hit the wall with nothing to show. It saved 33 cents, lost a language, and took 3.5× as long. This is the router's documented weakness, now visible: a cost-minimising router treats a one-run 1.00 at \$0 as a sure thing, and on a slow, variable stack it isn't. The fix belongs in the data, not the router. A pass-proportion needs enough runs behind it before a \$0 route should be trusted, and wall-clock needs to be part of the objective. I have asked ruvnet about evidence weighting ([#558](https://github.com/ruvnet/metaharness/issues/558)), and the regenerated feed has already moved hard Python back to cloud (1/2 now).

**A fifth run: the hard benchmark with the budget (exp-105, 2026-12-08).** First I gave the router the evidence it lacked. Qwen4 + MTP ran hard Python, Go and TypeScript twice each and passed all six. MTP did not make these runs faster: 58, 93 and 70 minutes on average, about the same per turn as plain Qwen4. Hard-task turns carry about 130K tokens of context, so the time goes into reading the prompt, not into the generation MTP speeds up. Retrained with `--min-n 2 --max-minutes 90`, the router sent Go and TypeScript to plain Qwen4, Python to Qwen4 + MTP, C to GPT-6.2 Sol, and the other nine to Haiku. It predicted 13/13 for \$3.70. Result: **12/13, \$4.23, 356 minutes.** Python passed in 72 minutes. Go passed but took 109 minutes against a 72-minute average. TypeScript failed after 83 minutes: the model's reasoning used up its whole output budget on every continuation and it never produced an answer. That is a new failure mode, the first in 92 Qwen4 runs. The ten cloud cells cost \$4.23 alone, against a predicted \$3.70, because Haiku's Clojure and Objective-C runs cost about twice their means.

| hard, metaharness-routed | pass | cost | wall-clock |
|---|---|---|---|
| cheapest only, all cloud (exp-99) | 13/13 | \$4.83 | 106 min |
| cheapest only, one-run \$0 routes trusted (exp-101) | 12/13 | \$4.50 | 371 min |
| `--min-n 2 --max-minutes 90` (exp-105) | 12/13 | \$4.23 | 356 min |
| fixed Haiku 5.5 `low`, no router | 12/13 | \$4.30 | 104 min |

**So on hard work, the free model is not worth routing to.** On the routine benchmark each local cell is worth a few cents and takes minutes. On the hard one each is worth about \$0.36 of Haiku and takes an hour or more. The best case, three free cells, saves about a dollar for three extra hours. Two passing runs out of two is also weak evidence: plain Qwen4 has now passed 6 of 8 hard runs, and a bar of 1.00 over two runs cannot tell a 0.75 stack from a 1.00 one. On hard work the router should stay on cloud, which `--max-minutes 30` already does, or it needs an objective that prices time.

## Update 2026-12-16: metaharness drives a development task, and learns Lean

Everything above uses metaharness to *pick* a stack, after which retort measures it. In experiment 109 metaharness did the work itself. I added an escalation layer to `@metaharness/router` ([ruvnet/metaharness#588](https://github.com/ruvnet/metaharness/pull/588), ADRs 326–328) and used it to build a real system: the plausibility checker that exp-107 and exp-108 rebuilt from its design documents. The layer has three parts:

- **An effort-aware ladder.** Each model is tried at `low` and then `medium` before the next model up, and a free local model has no effort dial, so it is a single rung.
- **Development in stages.** Each stage has its own requirements, ladder and memory. Here a Rust stage (R1–R22, spec, simulator and Rust hot path) is followed by a Go stage (R23–R25, Go port and OpenTelemetry processor), and then a Lean stage (R34, a Lean 4 executable model that generates the expected test corpus). Each stage continues from the previous stage's passing code.
- **Memory in Darwin's `SimMemory`.** Every attempt is stored as a success or failure with the judge's diagnosis, in an append-only, hash-chained store. The next run's plan is read back from it.

**Where it started.** The memory was seeded from `optimal.json`'s routine (rest-api-crud) routes, so each stage began on what was cheapest for that language on simple code. Rust started on Haiku 5.5 `low`. Go started on the free local Qwen3-Coder-Next 80B under Hermes, the start I expected. Lean has no route anywhere in `optimal.json`, so it started cold at the bottom of the ladder. Similarity is limited to the same language: matching on the task name alone would have handed Go's winner to Lean. Each attempt was an ordinary retort run, judged by the pinned evaluator, with the ruvnet-brain knowledge base connected, and a stage passed only if the judge found none of its requirements missing or partial.

| stage | attempt | stack | result | cost | minutes |
|---|---|---|---|---|---|
| rust | 1 | Haiku 5.5 `low` (the prior) | 21/22, R5 partial: simulator has no observability path or controllers | \$0.91 | 14 |
| rust | 2 | local Qwen3-Coder-Next (Hermes) | crashed: three invalid tool calls (`todo_list`), and Hermes stops | \$0 | 3 |
| rust | 3 | Haiku 5.5 `medium` | 20/22, R5 and R19 | \$1.07 | 16 |
| rust | 4 | Sonnet 5.5 `low` | 20/22, R19 and R20 | \$1.61 | 10 |
| rust | 5 | Sonnet 5.5 `medium` | 21/22, R20: threshold swap is not the atomic pointer swap ADR 8 asks for | \$1.91 | 12 |
| rust | 6 | **Opus 5.5 `low`** | **22/22** | \$3.32 | 13 |
| go | 1 | local Qwen3-Coder-Next (the prior) | crashed after 25 min: oMLX's memory guard stopped it at 49.5 GB on 1.5 M tokens | \$0 | 25 |
| go | 2–6 | Haiku `low`, `medium`; Sonnet `low`, `medium`; Opus `low` | 2/3 each time, the same clause of R25 | \$5.83 | 4–12 each |
| go | 7 | **Opus 5.5 `medium`** | **3/3** | \$4.52 | 17 |
| lean | 1 | local Qwen3-Coder-Next | crashed after 28 min: memory guard, 101K-token context | \$0 | 28 |
| lean | 2 | **Haiku 5.5 `low`** | **1/1** | \$0.62 | 12 |

**Result: all three stages met, 15 attempts, \$19.78, 5 hours 25 minutes**, inside a \$40 budget. The rest-api-crud routes did not carry over: Rust needed Opus where routine Rust needs Haiku, and Go needed Opus at `medium` where routine Go needs nothing. That is what the memory is for. The plan it now writes for the next run starts Rust on Opus `low`, Go on Opus `medium` and Lean on Haiku `low`, and skips every rung below each one as `below-known-success`.

**The free model was tried three times and failed three ways, none of which was about the code.** In Rust it emitted an invalid tool call three times, which ends a Hermes session. In Go and Lean it was continuing a codebase that already held the Rust core, so its context grew until oMLX's memory guard killed it at 25 and 28 minutes. Routine work never reaches that size, so the prior that sent Go to the local model was wrong for this task, and the memory now records that.

**Escalating without feedback wastes money.** Five Go attempts, from Haiku `low` to Opus `low`, failed the same clause of R25: the OpenTelemetry processor must recover from a panic by passing data through as UNCHECKED. That clause is in ADR 7 and in the requirement's own test. The diagnosis was in the memory after the first failure, but each new rung started fresh, so it never saw it. \$5.83 went on repeating one mistake, and Opus `medium` fixed it at \$4.52. The router's design had a repair stage (ADR 327), but it runs only after a whole climb has failed, so it never ran here. **Fixed the same day.** The router now gives every attempt the distinct diagnoses of earlier failures at its stage, from this climb and from memory, and this climb's best failed attempt ([ruvnet/metaharness#588](https://github.com/ruvnet/metaharness/pull/588), ADR-327 decision 5). Retort adds those diagnoses to the attempt's prompt. It also builds on the best failed attempt's code and lists that attempt's judge findings: the evidence (here, `processor.go:83` has no `recover()`) and the judge's suggested fix. A crashed attempt is never repaired from. A pass on top of earlier work is recorded as a repair, so the memory doesn't take it for a cold pass. **Measured the same evening (exp-110): \$0.47 instead of \$10.34.** I re-ran the Go stage from the same starting code with a fresh memory. Haiku `low` missed the same R25 clause again (\$0.45). Haiku `medium` was then handed that attempt's code and the judge's finding: `processor.go` had no `recover()`, and the suggested fix was to pass the data through UNCHECKED on a panic. It fixed it in 67 seconds for two cents. I checked the result by hand: the processor now recovers and emits UNCHECKED, and both Go test suites pass. Two attempts instead of seven, and 22 times cheaper. The waste in exp-109 was missing feedback, not missing capability. `optimal.json` now publishes the Go route as the whole chain (Haiku `low`, then Haiku `medium` repairing it, \$0.47), because the two-cent pass is not reproducible on its own.

**Lean, the new language, was the cheapest stage.** I expected Lean to be the hardest stage. In exp-108, Opus 5.5 got R34 only partly done while building the whole system. Given just that one requirement, on top of the working Rust and Go code, Haiku 5.5 `low` did it for \$0.62. I checked it by hand. `lake build` succeeds, and the corpus script regenerates all 11 scenarios from the Lean model and reports that they match the committed expected output, which the Rust core also passes. Haiku `low` is now in `optimal.json` as the plausibility Lean route, filed under `plausibility-prerelease` since 2026-12-17, when the task's name moved to the v0.1.0 release docs. It is marked with its scope ("stage lean: R34") and its source ("metaharness develop (exp-109), rung 2 of the climb"), so no reader takes it for a whole-task pass. The Rust and Go stage routes are published the same way.

**What this run doesn't show.** The three stages cover 26 of the 35 requirements. The finished codebase scores 27/35 on the whole spec, and the eight it misses are exactly R26–R33 (FFI, visualisation, the cold path, control filters), which no stage was given. Every attempt ran once, so each route rests on a single climb. The stage DBs are kept out of `master.db`: each attempt is judged on the whole spec but asked for one stage, so on the board it would read as a failing whole-task run. For the same reason I didn't run `retort recover`, which would re-judge the attempts and rewrite the findings the router acted on. Separately, setting up this run showed that the exp-108 Hermes knowledge-base smoke test was a false pass: Hermes' Python was too old to start any MCP server. Hermes now runs on Python 3.12 and the smoke checks the agent's own tool calls. Every Hermes attempt in this run had the knowledge base connected.

## Update 2026-12-19: the v0.1.0 docs, built for \$2.74

Plausibility shipped v0.1.0, and the task now seeds from the release docs: 21 ADRs instead of 16, and 43 requirements instead of 35. Experiment 114 was its first run. It used the same three stages, with the one new hot-path requirement (R36, template clusters) added to the Rust stage, and the best develop setup so far: feedback and repair inside the climb, and a local rung that fits in memory (Qwen4-35B-A3B on llama.cpp, about 20 GB, instead of the 80B that oMLX's memory guard killed).

| stage | attempt | stack | result | cost | minutes |
|---|---|---|---|---|---|
| rust | 1 | Haiku 5.5 `low` | 20/23: R5 (no three-zone payment topology), R16 (no bucket sketch), R36 | \$1.13 | 14 |
| rust | 2 | local Qwen4-35B, repairing attempt 1 | timed out at the 90-min wall | \$0 | 90 |
| rust | 3 | **Haiku 5.5 `medium`**, repairing attempt 1 | **23/23** | \$0.67 | 8 |
| go | 1 | **Haiku 5.5 `low`** | **3/3, first time** | \$0.29 | 5 |
| lean | 1 | local Qwen4-35B | timed out at the 90-min wall | \$0 | 90 |
| lean | 2 | **Haiku 5.5 `low`** | **1/1** | \$0.64 | 9 |

**Result: all three stages met for \$2.74 in 6 attempts**, against exp-109's \$19.78 in 15. Haiku won every stage, and Sonnet and Opus were never needed. I checked the finished build by hand, outside the judge. All 62 Rust tests pass. The Go port passes the golden corpus, including the template-cluster fixture, and the OpenTelemetry processor's tests pass. The Lean model agrees with the Rust verdicts bit for bit on all 12 scenarios, 61,353 records.

**Repair did the work in Rust.** Haiku `medium`, handed the first attempt's code and the judge's three findings, met the stage in 8 minutes for 67 cents. In exp-109, without feedback, Rust climbed six rungs to Opus. Go needed no help this time: Haiku `low` met the fail-open clause of R25 first time, the clause it missed five times in a row in exp-109. The v0.1.0 docs may state it more plainly. Three things changed at once (the docs, feedback and the local model), so the \$17 saving can't be split exactly between them. It is one run.

**The free model cost nothing but used three of the four and a half hours.** Qwen4 didn't crash this time. It was generating for 161 of its 180 minutes, at 48 tokens a second and about 3,000 tokens per reply, and each attempt handed most of its work to one `delegate_task` sub-agent (counted later from Hermes' session store). The Rust sub-agent reported all tests passing just before the wall. The Lean one spent 55 minutes compiling small probe programs to check the Lean API and never started the model. For now the free model is off the ladder for stages this size, until its work context can be narrowed to a slice of the task. Without it, the cloud attempts took 36 minutes. One mistake was mine: R36's check needs the cluster fixture to pass in both Rust and Go, but I gave it to the Rust stage only. The finished build meets it in both.

## Update 2026-12-25: a free model does most of the build

Experiment 114 parked the free model for large stages because Qwen4 hit the 90-minute wall twice. Since then a second free model, Muse Glimmer 1.5 30B, has passed the hard benchmark 16 times in 16. So I ran the same staged build again (exp-122) with Muse as the local rung, a 240-minute wall, and no priors, so every stage tried Muse first. R36 moved to the Go stage, where its check can be met.

The first try at the Rust stage measured nothing. The laptop's lid was closed on battery from 08:15 to 22:52, and a closed lid sleeps the Mac even with `caffeinate` running. Muse's attempt died after waiting 22 minutes for its model server, which was asleep. Haiku 5.5 `medium` then met the stage, but its 95 minutes of work took 11.7 hours, stalled for a quarter of an hour before each of 163 API retries. Claude Code's own timer stops while the machine sleeps, so the reported minutes looked normal; the stream's timestamps and the power log gave it away. The Go and Lean stages ran after the lid was opened. I re-ran the Rust stage on its own the next morning (exp-124), plugged in, with a driver that refuses to start on battery, holds a system-sleep assertion, and fails the run if the power log shows any sleep in its window. It showed none.

| stage | attempt | stack | result | cost | minutes |
|---|---|---|---|---|---|
| rust (exp-124) | 1 | **Muse, local** | 20/22: R5 partial (no customer-load driver or diurnal load), R6 (scenarios hardcoded, not TOML files) | \$0 | 99 |
| rust (exp-124) | 2 | **Haiku 5.5 `low`**, repairing attempt 1 | **22/22** | \$0.28 | 7 |
| go (exp-122) | 1 | **Muse, local** | **4/4, first time** | \$0 | 118 |
| lean (exp-122) | 1 | **Muse, local** | **1/1, first time** | \$0 | 123 |

**Result: \$0.28 of cloud spend for all three stages**, against \$2.74 in exp-114, and the first develop stages won by a free model. Muse wrote the Go port, the OpenTelemetry processor, the Lean model, and 20 of the 22 Rust requirements. Haiku `low` needed only the judge's two findings to finish the Rust: it turned hardcoded scenarios into 11 TOML files and filled in the load model. I ran the final Rust build's tests by hand, outside the judge: all 54 pass.

**The trade is time.** The local stages took 99, 118 and 123 minutes, about 5.7 hours, where exp-114's cloud attempts took 36 minutes. For a build that runs overnight that is free; for one somebody is waiting on, start at Haiku.

**Muse split the work.** The local rung's prompt invites it to hand self-contained sub-tasks to `delegate_task` sub-agents. In the Rust stage Muse did that twice (47 and 23 minutes) and kept only 20 calls and 21,700 output tokens for itself. The largest context the model server saw was 125K tokens, so the context engine never needed to compact, and the compaction fix from exp-119 is still untested in a real run.

**Caveats.** One climb per stage. The Go and Lean stages continued from Haiku's Rust code from exp-122, not from exp-124's. The stage attempts stay out of `master.db`, as in exp-109 and exp-114, because each is judged on the whole spec but asked for one stage.

## Try it

The router, the translator and the routes are open source. From any repository with Node 20+ (until the package is on npm, run it from a retort checkout as `node packages/retort-route/bin/retort-route.mjs`):

```bash
# which stack should do routine work in Rust? (pulls retort's published optimal.json)
retort-route route --task rest-api-crud --language rust

# cloud only, as JSON, for the hard benchmark
retort-route route --task brazil-soccer-mcp --cloud-only --json

# your own measurements first, published frontier results second
retort-route route --task rest-api-crud --feed ./optimal.json --feed published

# trust only cells measured at least twice, and skip anything that averages over 30 minutes
retort-route route --task rest-api-crud --min-n 2 --max-minutes 30

# export metaharness's training format to feed @metaharness/router yourself
retort-route dataset --task rest-api-crud --out routing-dataset.json
```

Every answer says which feed it was trained on (path, SHA-256, generation time, runs behind it), how many runs the chosen cell rests on, and every other candidate the router considered.

## What's next

- **Make the free route faster, then re-route: done (exp-104).** MTP moved four languages from Haiku back to \$0, and the budgeted routine benchmark now costs eight cents. The remaining slow cell is Erlang: MTP passed it once in two, and plain Qwen4 twice in three, so it stays on Haiku.

- **A second free model in the feed (exp-116, 2026-12-20).** Muse Glimmer 1.5 30B passed all 13 routine languages once each, every one inside the hour, including Erlang in 30 minutes where plain Qwen4 took 65 on average. In the published routes it now takes only Rust, the one language where Qwen4 has a crash on record; everywhere else the router's tie-break prefers Qwen4's better-replicated \$0 cells. Under the budgeted settings (`--min-n 2 --max-minutes 30`) its single runs don't qualify yet. **Update 2026-12-21 (exp-117): they held, but the routes did not move.** The second runs passed 5/5, but every one was slower than the first, and Muse's Erlang mean rose to 34.9 minutes, over the 30-minute budget. The budgeted router still sends Erlang to Haiku and gives the same 13 routes as before: Muse's new two-run cells tie at \$0 with Qwen4's better-replicated ones, and Java and Rust still have one Muse run each. So I did not re-run the routed benchmark; nothing it would do had changed. Erlang needs a free model that averages under 30 minutes, and none does yet. **On the hard benchmark (exp-118, 2026-12-21)** a second run gave Muse two passes each in Python, Go and TypeScript, and with `--min-n 2 --max-minutes 90` the router now sends hard Python and TypeScript to Muse instead of Qwen4 + MTP. Both are free, so the predicted bill does not move. The other ten hard languages stay in the cloud. **Rust on the hard benchmark (exp-119, 2026-12-23):** Muse passed it once, the first free pass there, so the unbudgeted router now sends hard Rust to Muse instead of Haiku 5.5 `low`. With `--min-n 2` it stays on Haiku until a second run. **Replicates (exp-120/121, 2026-12-23):** Muse now has three hard-task passes in each of the four main languages and one in each of Java, C#, Clojure and Swift. With `--min-n 2 --max-minutes 90` the router sends hard **Python, Rust and TypeScript to Muse** and Go to Qwen4. Rust is the move: it was Haiku 5.5 `low` at \$0.36 a run and is now free. The single-run Java, C# and Swift cells pass the cost filter but not `--min-n 2`, so they stay on Haiku. Muse also needed a `local_presets` entry in `config/metaharness.yaml` before the router could name it; without one the route command refused to run.

- **The hard benchmark with a budget: done (exp-105), and it did not pay.** 12/13 for \$4.23 in 356 minutes. Free local cells are worth too little on hard work to justify their time and variance. On hard work, route cloud-only or use a short budget.
- **Weight by evidence and time: done, partly.** `--min-n` and `--max-minutes` (exp-102) are filters. The next step is a real objective that prices time, so "\$0 but two hours" can be weighed against "\$0.02 and two minutes" instead of cut off at a threshold.
- **Fill the thin cells.** Run GPT-6.1 Terra on routine C# and hard Go, and repeat the single-run hard routes (Erlang, C, Elixir), so fewer routes rest on one run.
- **Cold start: a ramp for a codebase with no history.** Everything above routes from earlier results, and a new codebase has none. `retort metaharness ramp` runs each cell on the cheapest stack of a ladder and escalates only the cells that fail, stopping at the first stack that passes. That is metaharness's own advice for cheap-to-frontier cascades, applied across whole stacks. The first test (exp-107) climbed from a free local model through GPT-6 Luna, Haiku 5.5, GPT-6.1 Terra and Sonnet 5.5 to Opus 5.5 on a new task: rebuilding a real system from its design documents. **Nothing on the ladder fully passed.** Haiku 5.5 (\$1.57) and Opus 5.5 (\$7.83) both reached 34 of 35 requirements and missed the same one: neither fetched a pinned external library the design names, and both wrote their own instead. Sonnet 5.5 reached 29, the two GPT models at `low` 18 and 16, and the local rung crashed on a context-compaction fault. Two lessons for the ramp. The ladder's order is not the capability order: Haiku matched Opus at a fifth of the cost. And a bar of "full pass" lets one shared residual push the ramp to the ceiling. A coverage bar of 0.97 would have stopped at Haiku and named the one requirement left for a person or a stronger tier. The re-run with a knowledge-base tool (exp-108, ruvnet-brain MCP on every rung) cleared that shared requirement for Haiku and Opus, and nothing passed anyway. Opus again stopped at 34/35, now on the Lean model, and Haiku fell to 30. The same 0.97 bar would have stopped at Opus this time, for \$13.72 across the ladder. The residual a ramp reports moves from run to run, so a cold-start answer from one run per rung is a starting point to replicate, not a route.
- **Metaharness as the developer: done once (exp-109).** It built three stages of a real system, learned a Lean route, and wrote its own plan for the next run. Feedback and repair from the best failed attempt went in the same day, and on the Go stage they cut the cost from \$10.34 to \$0.47 (exp-110). With both, the v0.1.0 docs were built through the Lean stage for \$2.74 in 6 attempts, all Haiku 5.5 (exp-114). **With Muse as the free rung (exp-122, exp-124, 2026-12-25) the cloud bill fell to \$0.28:** Muse met Go and Lean and 20 of 22 Rust requirements, and Haiku `low` repaired the rest. Next: give the remaining requirements (R26–R33) their own stages, and repeat the climb to see whether the Muse starts hold.
- **Costs corrected (2026-12-14).** Runs that needed the self-repair second attempt had recorded only the second attempt's cost. 166 such runs were corrected. No route changed; the fixed-stack comparison rows above rose slightly, and Haiku's hard total is now \$4.30, not \$4.28.
- **Upstream.** I've offered the measured dataset to ruvnet as a seed corpus for metaharness, and asked about evidence weighting and per-example costs: [ruvnet/metaharness#558](https://github.com/ruvnet/metaharness/issues/558).

The full write-up, raw data and every run's archived workspace are in the retort repo: [the optimal stack](https://github.com/adrianco/retort/blob/main/optimal-blog.md#or-let-metaharness-route-it), [experiment 99](https://github.com/adrianco/retort/tree/main/experiments/adrianco/experiment-99-metaharness-router), and [how the routing works](https://github.com/adrianco/retort/blob/main/docs/metaharness.md).
