# The Unit of Choice Is Model × Thinking Level, Not Model

*Published 2026-07-25 · updated 2026-12-23 — Adrian Cockcroft*

For a year the question has been "which model should I use?" That question is underspecified. Every frontier model now has a **thinking-level** dial, and on the evidence below the dial moves cost more than the model choice does — while moving the result not at all.

One task (a "bookshop" REST API), one prompt, one judge throughout. First four Claude versions × five thinking levels, three replicates each — **21 cells, 63 runs, zero failures**. Then the same sweep against **OpenAI's GPT-5.6 Terra**, to see whether any of it is a Claude peculiarity. It isn't, but the two vendors turn out to have built the dial to do different things.

## Update 2026-09-24: two model generations later, the finding has only got stronger

This page's original sweep spanned **16×** across four Claude versions. Five later sweeps have held the conclusion and widened the number, most recently Sonnet 5.5 (exp-77) and Haiku 5.5 (exp-84, every level 1.00, `max` 25–36× the cost of `low`).

**Opus 5.5 (exp-74, six levels × two languages, n=3 a cell) is the cleanest version of this experiment yet, because it varies only the dial.** All 36 runs scored 1.00. Python: **\$0.38 and 35 s at `low`, against \$10.26 and 2017 s at `max`** — **27× the money and 58× the wall-clock for an identical result.**

| Opus 5.5, python | wall | cost | vs `low` |
|---|---:|---:|---|
| **low** | **35 s** | **\$0.38** | — |
| medium | 84 s | \$0.59 | 1.6× |
| default | 83 s | \$0.59 | 1.6× |
| high | 132 s | \$0.79 | 2.1× |
| xhigh | 675 s | \$3.04 | 8.0× |
| max | 2017 s | \$10.26 | **27×** |

**The newer release made the dial *steeper*, not flatter.** Opus 5's own ladder spanned 15.6× in cost; 5.5's spans 26.9×. The reason is the useful part: the **bottom** fell — `low` got 2–3× cheaper — while `max` did not. The penalty for leaving the dial turned up has roughly doubled between releases.

**`max` is also unpredictable, not merely expensive.** Three python runs at `max` took 1030, 1688 and 3333 seconds — a 3.2× spread inside one cell, against `low`'s 34, 34, 38. At the top of the dial you cannot predict a run's completion time within a factor of three.

**`default` moved between releases.** On Opus 5 it behaved like `high` (270 s); on 5.5 it lands on `medium` (83 s). Anyone who never passes `--effort` is on a different rung than they were, without having changed anything — which is the sharpest possible statement of this page's thesis: **the dial is part of the stack, and a version bump can move it under you.**

**The caveat, stated rather than buried:** the Claude Code CLI moved 2.1.197 → 2.1.280 between the Opus 5 baseline and the 5.5 run, and the CLI *is* the agent here — so cross-model comparisons on this page are *stack* results, not pure model results. Evidence against a plain harness explanation: the per-level saving runs −82 s, −75 s, −248 s, −41 s, **+509 s**. It changes sign, which a constant overhead cannot.

**A point release can be the cheaper one (2026-11-08).** GPT-6.1 Terra at `low` passed all thirteen routine languages at a median \$0.045 a run (exp-92/93), about a fifth of GPT-5.6 Terra on the same task. It costs \$1/\$5 per million tokens against 5.6 Terra's \$2.50/\$15, so newer does not always mean dearer. The operating-system layer broke instead: after macOS 27.2, `git` refused to run until the Xcode license was re-accepted, and the daily model scan, which commits with git, stopped silently for 16 days. After any OS or Xcode update, check that git works before trusting a scheduled job.

**A per-token price cut is not a per-run price cut (2026-11-12).** Fable 5.2 lists at \$8/\$40 per million tokens, 20% below Fable 5.1, and it passed all thirteen routine languages at `low` (exp-94/95, one run each). On the four cells both versions have run in isolation, though, 5.2 used 1.2–1.8× the tokens and was no faster, so a run cost only 2–17% less (\$0.52–0.67 against \$0.63–0.75). I first reported it as 31–49% cheaper; that compared against a 5.1 baseline that still pooled the contaminated exp-65 runs with their isolated re-run. Read a price cut as an upper bound on the saving, and compare only against isolated baselines. On the hard task (exp-97, 2026-11-14) 5.2 at `low` cost \$5.43 a run, about half of Fable 5's \$10.47, but Fable 5 ran at default effort, so most of that gap is the dial, not the release. Against Opus 5.5 at `low` on the same cells, Fable 5.2 used about the same tokens (1.79M against 1.70M a run) and cost 1.3–2.7× as much, so the difference is the per-token price, not extra work. A newer, cheaper Fable still does not undercut the cheaper Opus.

**…and the opposite can happen: a small price cut that becomes a large run saving (2026-11-22).** GPT-6.2 Astra lists at \$8/\$40, 20% below GPT-6 Astra's \$10/\$50. I compared the six cells both versions have run (four routine, two hard), using GPT-6 Astra's isolated re-run (exp-82) as the baseline. 6.2 cost **2.2–3.3× less** per run and finished **1.6–2.6× faster** (exp-98), on 18–47% fewer tokens. So most of the saving came from doing less work, not from the price. This is the reverse of Fable 5.2, where a 20% cut bought 2–17% because the new release used more tokens. A list-price change says nothing about which way a release moves the bill; only a matched run does. The same release's cheaper sibling, **GPT-6.2 Sol** (\$2/\$10), cleared 25 of 26 cells but cost more per run than GPT-6.1 Terra on routine work, which lists at half its price.

**No price change at all, and still a saving (2026-12-20).** GPT-6.3 Astra lists at the same \$8/\$40 as 6.2 Astra. On the full 13×2 grid at `low` (exp-115, one run per cell, matched against exp-98) it cost **9–13% less per task** (\$3.90 against \$4.47 routine, \$9.85 against \$10.80 hard), on about 5% fewer tokens, with the same mean wall clock (109 s and 255 s). Pass counts held at 12 of 13 on each task, with C# again the miss. The Codex CLI moved 0.171 → 0.179 in between, and that changed one number without changing any work: 0.179 logs a new kind of step, so the step count more than doubled. Counted like for like, 6.3 ran about a quarter more shell commands than 6.2, and still cost less.

**Same price, and the answer depends on the dial (2026-12-23).** Opus 5.6 and Sonnet 5.6 list at the same prices as 5.5. I re-ran both 5.5s the same day, on the same CLI, in a 32-run half fraction of model × effort × language on the routine task (exp-123), so this comparison has none of the CLI-version caveat above. All 32 passed. Averaged over `low` to `xhigh`, Opus 5.6 is 40% cheaper (\$0.44 against \$0.73 a run) and Sonnet 5.6 6% dearer (\$0.23 against \$0.22, close to Anthropic's own "about 10%"). Those averages hide the real change. **The 5.6 effort ladders are nearly flat:** Opus 5.6 spans 1.5× from `low` to `xhigh`, against 5.5's 9.8×. So at `low` each 5.6 costs about twice its predecessor, and at `xhigh` Opus 5.6 is three times cheaper. This page's opening claim, that the dial moves cost more than the model does, holds for 5.5 and not for 5.6. Which version is cheaper depends on where you set the dial.

**Version changes now arrive faster than models, and they break pricing before they break code (2026-10-18).** Three tool releases in three weeks would have corrupted a result if a one-run smoke test had not caught them first: Claude Code 2.1.282 billed Sonnet 5.5 at ~1.9× its list price and 2.1.287 billed Haiku 5.5 at ~40× (both reported `costBasis: unknown`); codex-cli 0.156.1 refused GPT-6.1 Sol on a ChatGPT account; and Hermes v0.22.2 shipped without a dependency on Python 3.11, so every tool call failed. The policy here is now to run the latest version of everything and record it, and to treat a new release as unverified until a smoke run prices at list and completes. *(2026-12-23: a context-engine plugin upgrade for Hermes refused its own existing database because of file permissions, and Hermes quietly ran without it. "Completes" is not enough. The smoke run has to show that the new component actually did its job.)*

**A second confound, found 2026-10-04:** the Opus 5.5 ladder above ran with the agent inheriting the machine owner's MCP servers, plugins and instructions, while the Opus 5 baseline was clean. Isolating the agent lowered cost by 17–49% for every other model re-run (39% on Sonnet 5.5, measured head-to-head), so if anything 5.5's advantage at `low` is understated here. The isolated Opus 5.5 re-run (exp-79) can't settle it: it ran on a newer CLI (2.1.284) that wrote 59–77% more output for the same work, and later isolated runs on 2.1.287 went back to the original volume. One more instance of the point this page makes: the agent version is part of the stack, and it moves the bill.

---

## The original sweep: every cell passed, and the bill spans 16×.

| model | effort | turns | tokens | **cost** | seconds |
|---|---|---:|---:|---:|---:|
| **Opus 4.8** | **default** | 9.3 | 245 K | **$0.42** | 79 |
| Opus 4.8 | low | 10.3 | 272 K | $0.57 | 83 |
| Opus 4.8 | high | 14.0 | 393 K | $0.60 | 117 |
| Opus 4.7 | low | 7.3 | 273 K | $0.61 | 56 |
| Opus 4.8 | medium | 12.7 | 348 K | $0.66 | 97 |
| Opus 4.7 | medium | 8.7 | 329 K | $0.67 | 65 |
| Opus 4.7 | default | 10.3 | 397 K | $0.75 | 91 |
| **Opus 5** | **low** | 15.7 | 432 K | **$0.75** | 114 |
| Opus 4.7 | high | 11.7 | 451 K | $0.79 | 97 |
| Opus 5 | medium | 18.0 | 436 K | $0.86 | 142 |
| Fable 5 | low | 8.0 | 131 K | $0.91 | 49 |
| Opus 4.8-fast | default | 11.5 | 204 K | $0.95 | 125 |
| Opus 4.7 | max | 14.0 | 588 K | $1.13 | 171 |
| Fable 5 | high | 13.3 | 369 K | $1.13 | 109 |
| Fable 5 | medium | 10.3 | 245 K | $1.16 | 75 |
| Fable 5 | default | 13.0 | 352 K | $1.21 | 107 |
| Opus 5 | default | 31.0 | 950 K | $1.38 | 270 |
| Opus 4.8 | max | 15.3 | 628 K | $1.45 | 326 |
| Opus 5 | high | 30.7 | 1,072 K | $1.77 | 399 |
| Fable 5 | max | 13.7 | 428 K | $2.28 | 241 |
| **Opus 5** | **max** | 43.7 | 2,337 K | **$6.75** | 1,110 |

**Every row is pass-proportion 1.00.** Not "mostly" — all 63 runs fully implemented the spec, tests executing, verified by an independent judge. The cheapest configuration costs **$0.42** and the dearest **$6.75**: a **16× spread buying literally nothing** on this task.

## The dial is a bigger lever than the version

Compare the two axes directly.

**Within one model, changing only the thinking level:**

| model | low → max | cost multiple |
|---|---|---:|
| Opus 4.7 | $0.61 → $1.13 | 1.9× |
| Opus 4.8 | $0.57 → $1.45 | 2.5× |
| Fable 5 | $0.91 → $2.28 | 2.5× |
| **Opus 5** | **$0.75 → $6.75** | **9.0×** |

**Between models, holding the thinking level fixed:**

| effort | cheapest → dearest | cost multiple |
|---|---|---:|
| low | $0.57 (4.8) → $0.91 (Fable 5) | 1.6× |
| default | $0.42 (4.8) → $1.38 (Opus 5) | 3.3× |
| max | $1.13 (4.7) → $6.75 (Opus 5) | 6.0× |

Two things fall out. **At `low`, the four model generations nearly converge** — 1.6× apart, and all perfect. Most of what looks like "the new model is expensive" is the new model *thinking harder by default*, not the weights being pricier. And **the two axes interact**: Opus 5 responds to the dial 9×, where the older models respond 2×. The newest model is both the most expensive at its default and by far the most sensitive to the setting.

The practical consequence is concrete: **Opus 5 at `low` ($0.75) is cheaper than Fable 5 at its default ($1.21) and half the price of Opus 5 at its own default.** If you want the newest model, the dial — not the version — is what decides your bill.

## Why cost tracks turns, and turns tracks the dial

The mechanism is unchanged from earlier versions of this post, and it is the part that has held up under every re-measurement.

Cost follows the **number of agentic turns**, not per-turn speed. Seconds-per-turn is roughly flat; what varies is how many steps the loop takes. And token cost grows *faster* than turns because **every turn re-reads the whole accumulated conversation from cache**. Opus 5 at `max`: 43.7 turns, and 2.34 M tokens against roughly 33 K actually generated. Cache reads are individually cheap, which is why the bill is $6.75 and not absurd — but they dominate the totals, and they scale with roughly the *square* of the step count.

So the dial's mechanism is simple: more thinking → more steps → quadratically more re-read context. That is why `max` costs 9× on the model that takes the most steps to begin with.

## What the dial does not buy

Nothing measurable here. Every level, every model: 1.00.

That is a real finding *and* a bounded one. This is **one language on a routine task**, where the ceiling was already saturated — with everything at 1.00 there is no headroom in which a difference could show. Thinking level may well earn its cost on genuinely hard work, and nothing in these 63 runs tests that. It is the obvious next experiment.

The honest summary: **on work your stack already handles, the dial is pure expense. On work it doesn't, we don't know yet.**

## The version story, corrected

An earlier version of this post described a smooth generational climb — Fable 5 10.7 turns → Opus 4.8 17.3 → Opus 5 36.0 — and built a narrative on it. Measured **in one batch**, with the thinking level held at the historical default, three of those generations are indistinguishable:

| model | in-batch turns (n=3) | previously published | ratio | source of the old figure |
|---|---:|---:|---:|---|
| Opus 4.8-fast | 11.5 | 11.3 | **1.02×** | exp-7 |
| Fable 5 | 13.0 | 10.7 | 1.21× | exp-10 |
| Opus 5 | 31.0 | 36.0 | **0.86×** | exp-46 |
| **Opus 4.7** | **10.3** | 17.2 | **0.60×** | **exp-6** |
| **Opus 4.8** | **9.3** | 17.3 | **0.54×** | **exp-6** |

Three of five replicate closely. The two that don't both come from **exp-6**, the oldest source — so the "gradual climb" was substantially one old experiment's inflated middle. Corrected: **4.7, 4.8 and Fable 5 all sit around 9–13 turns; Opus 5 alone takes ~2.7× that.** Not a trend across versions — one model behaving differently.

*(A note on how that was found: the cross-version comparison had been assembled from experiments run months apart on different harness versions. The fix was to re-run every arm in a single batch. If you take one methodological point from this post, take that one.)*

## A second vendor: the dial does something completely different at OpenAI

Everything above is Claude. If "the dial costs more than the model" were really about thinking level rather than about one vendor's tuning, it should show up elsewhere — so the same experiment was run against **OpenAI's GPT-5.6 Terra**, driven by `codex exec`.

Terra is the right comparison because GPT-5.6's three tiers price onto the Claude ladder rather than against it: **Luna (\$1/\$6) ↔ Sonnet · Terra (\$2.50/\$15) ↔ Opus · Sol (\$5/\$30) ↔ Fable.** Opus is the strongest Claude pick in most cells today, so Terra is its price-peer. Both CLIs expose exactly the same five levels — `low, medium, high, xhigh, max` — so the dial can be set identically on both sides. **Python and Go, n=2, 20 cells. Every one scored 1.00.**

| effort | Terra | Opus 5 | ratio | Terra time | Opus 5 time | Opus 5 turns |
|---|---:|---:|---:|---:|---:|---:|
| low | $0.19 | $0.81 | 4.3× | 112 s | 136 s | 16 |
| medium | **$0.15** | $1.14 | 7.6× | 105 s | 222 s | 20 |
| high | $0.18 | $1.84 | 10.2× | 132 s | 401 s | 30 |
| xhigh | $0.22 | $4.63 | 21.0× | 169 s | 909 s | 62 |
| **max** | $0.35 | **$14.21** | **40.6×** | 254 s | 1669 s | **92** |

**Terra's most expensive setting is half the price of Opus 5's cheapest.** At matched `max` the gap is forty-fold — for an identical, independently-judged 1.00 on the same task.

But the interesting column is the last one, because it shows the two dials are not the same instrument. **Terra's agent steps stay flat across the entire range — 10 to 19 — no matter where the dial is set. Opus 5's climb from 16 to 92.** Turning the dial up on Opus 5 buys *more agentic iteration*; turning it up on Terra appears to buy *deeper reasoning inside a roughly constant number of steps*.

That distinction is exactly the mechanism this post has been building toward. Cost tracks turns, and turns re-read the accumulated conversation, so a dial that adds steps compounds and a dial that doesn't, doesn't. The per-token price difference between the two models is only about 2.4×; the rest of the 40× is turns. **The thesis survives contact with a second vendor — but the vendors have made opposite choices about what the dial should do.**

There is a second, smaller surprise. **OpenAI's flagship tier defaults to the *lowest* reasoning setting** (Sol defaults to `low`, while the cheaper Terra and Luna default to `medium`), where Claude's default sits near `high`. So "newer models think harder by default" — the tempting explanation earlier in this post — is not a law about frontier models. It is a product decision, and two vendors made it in opposite directions.

This is also why the comparison had to set effort explicitly on both sides. `default` is not a shared operating point: comparing out-of-the-box settings would have compared two companies' packaging choices and called it a model difference, and would have shown a muddled ~9× instead of the clean 4×→40× interaction.

*(Getting a trustworthy number out of Codex took four fixes first, none of which were visible without running it: the telemetry parser was written to an event shape the CLI does not emit and recorded **0 tokens, 0 turns**; input and output tokens were double-counted against their own cached and reasoning subsets, inflating cost ~490%; a ChatGPT subscription reports **no cost at all**, so Codex would have logged \$0 and won every cheapest-stack ranking on an unmeasured number; and Codex's `turn.completed` fires once per invocation rather than per step, so recording it as "turns" would have placed it at the bottom of this post's own axis looking impossibly efficient. Cost here is list-price-per-token — the same basis Claude's CLI reports and does not bill on a Max plan.)*

## It isn't a Claude phenomenon

The same cell run on local models, driven by the Hermes agent over oMLX on a 64 GB laptop:

| stack | n | turns | replicates |
|---|---:|---:|---|
| Qwen3.6-35B (local) | 3 | **12.0** | 10, 8, 18 |
| Qwen3-Coder-Next 80B (local) | 3 | **24.7** | 44, 17, 13 |

Placed on the same axis: **Opus 4.8 9.3 · Opus 4.7 10.3 · 35B 12.0 · Fable 5 13.0 · 80B 24.7 · Opus 5 31.0.** A 35B open-weights model on a laptop sits in the same cluster as three Claude generations, and the 80B sits with Opus 5 well above it. Two vendors, a 20× parameter range, and the same two-group split — which points at **how a model was tuned to behave in an agent loop** rather than at scale or architecture. With Terra above, that is now three independent lineages saying the same thing: step count is a tuning decision, not a capability tier.

Caveat worth keeping: the 80B's replicates span 44/17/13, a 3.4× spread. A single 80B run tells you very little.

## What to actually do

1. **Pick a (model, effort) pair, not a model.** The pair spans 16× in cost here; the model alone explains a minority of that.
2. **On routine work, turn the dial down.** `low` cost 1.6× less than `default` on average and changed no outcome. The CLI default is not the cheap end.
3. **If you want the newest model, run it at `low`.** Opus 5 at `low` undercuts Fable 5 at its default. Opus 5 at `max` costs 16× the cheapest cell for the same passing app.
4. **Check what your vendor's dial actually does.** On Opus 5 it adds agentic steps and compounds; on Terra it doesn't move step count at all. Same five names, different instrument — so a rule of thumb learned on one model does not transfer.
5. **Don't generalise any of this to hard tasks.** Everything above saturated at 1.00. The dial's value, if it has one, lives where the ceiling isn't already hit — and nothing here tests that.

---

*Method: `python × bookshop × prompt=neutral`, n=3 per cell, judged by an independent Opus 4.8 against a pinned requirement checklist; a run passes only if it implements the whole spec. Cost is list-price-per-token — the basis every metered stack here is recorded on, and one that does not vary with whose subscription happened to pay. Data: [`master.db`](master.csv), experiments `adrianco/experiment-49-versions-cloud` (Claude × effort) and `adrianco/experiment-55-terra-vs-opus5-effort` (cross-vendor, matched effort).*
