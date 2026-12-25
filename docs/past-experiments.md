# Past experiments — completed runs & rejected candidates

Append-only log of finished work, in **increasing experiment order**. Each entry is the
**result** (the pre-registration plan lived in [`future-experiments.md`](future-experiments.md)
before launch and is removed from the queue once the run lands). Rejected / parked model
candidates are recorded at the end. The live queue of what to do next is in
[`future-experiments.md`](future-experiments.md).

Local-model work runs on a **MacBook Pro M5, 64 GB** (GPU wired limit ~56 GB), serving MLX
models via **oMLX** and driving them with the **Hermes** agent (+ `hermes-lcm` context engine).
Credits: **Birgitta Böckeler** ([local-models writeup](https://martinfowler.com/articles/exploring-gen-ai/local-models-for-coding-experiences.html))
and **kamihack** (oMLX / model / tool-template pointers).

---

## Completed experiments

### exp-16–20, 22, 23 — the early local exploration
Full per-cell results are under each `experiments/**/RESULTS.md`. Key findings: **exp-16**
(Qwen3-Coder-30B via llama.cpp) — context is the first-order lever (0.08 @32K → 0.33 @128K).
**exp-17** — the Hermes agent vs `omp`. **exp-18** — Hermes-lcm + Qwen3.6-35B cracked TypeScript
(0.38, the best local result at the time). **exp-19** — prompt factor on the 35B (ATDD worst,
0/3). **exp-20** — 35B × 9 languages (niche-language wall). **exp-22** — 80B first-try 0.33 < 35B
0.50 ("bigger isn't better", later shown to be a compaction artifact — see exp-34/38). **exp-23**
— Devstral via llama.cpp, 0.17 (wrong harness). ⚠️ **All exp-17→27 Hermes runs are understated
floors**, not measurements — they ran through the temp=1.0 and write-refusal bugs (see *Harness
bugs* below); the exp-28+ re-baseline supersedes them.

### exp-21 — self-repair with evaluation feedback (35B)
Gave exp-20's near-miss failures a second try, seeded with their own code + the evaluation
feedback. **Repair roughly doubled pass-proportion 0.11 → 0.22, but only on mainstream
languages** — the niche-language wall held (a true capability ceiling, not something feedback
rescues). Scoring rule (still in force): a repaired pass counts **half credit** toward
pass-proportion (it needed the eval handed to it), while all quality metrics stay at their true
final values. This is the same mechanism as the default inline second-chance now baked into
every run; the self-repair *method* is reused by the queued exp-41 (iteration-2 on the 80B).

### exp-24 — KV prefix cache (resolved: no help)
Turned oMLX's on-disk prefix cache on and re-ran the identical 80B grid
([RESULTS](../experiments/adrianco/experiment-24-qwennext80b-cached/RESULTS.md)). Pass-proportion
**0.33 → 0.33**; the cache *hits* (88K prefix restored in ~2.5 s vs ~150 s cold) but our runs are
**generation-bound, not prefill-bound**, so faster prefill doesn't convert to reliability. Leave
the cache on for free prefill latency, but expect nothing from it. (Operationally: keep the
paged-SSD cache **small** — a 120 GB cap silently fills the disk; 5 GB is plenty.)

### exp-25/26 — the hard task on the local 35B (resolved)
**exp-25:** the 35B copes with brazil-bench in Python (1/3 clean MCP server, req_cov 1.0), not Go
(0/3); overall 0.17, half the runs hit the 30-min wall (generation-bound). **exp-26:** doubling
the timeout to 60 min lifted pass 0.17 → 0.33, crashes 3 → 1, and Go went from all-zeros to a
0.92-req-coverage near-miss. The wall was masking capability; the residual gap is now capability
(Go's last mile), not budget. **Next speed lever is throughput (MTP), not more wall-clock.**

### exp-27 — sampling fractional factorial (35B) — the sampling tier of issue #40
Res IV 2^(4-1), 8 presets over temperature/top_p/top_k/repetition_penalty
([RESULTS](../experiments/adrianco/experiment-27-sampling-ff/RESULTS.md)). Overall **0.83
pass-proportion vs ~0.45 at the old temp=1.0 default.** Main effects: **repetition_penalty 1.1 is
harmful** (−0.25 pass, owns all 4 stall-crashes); top_p 0.95 > 0.85 (+0.17); top_k 20 slightly >
off; **temperature 0.2 ≈ 0.7 (zero effect — the win is getting OFF 1.0, not the precise value).**
Best config ≈ Qwen's own rec (temp ~0.6, top_p 0.95, top_k 20, no rep penalty). `min_p` dropped
(oMLX strips it). This established the correct local sampling now baked into optimal-blog's
forbidden settings, and revealed that every prior local number was understated.

### exp-28 — the local re-baseline (35B arm)
At correct sampling (temp 0.6, top_p 0.95, top_k 20, no rep penalty) and a **true 256K context**,
the 35B on bookshop mainstream: **python 3/3, go 3/3** (both were ~0.5–0.67 at the broken temp=1.0
stack — the old numbers badly understated); typescript 0/3 ("tests did not run"); rust 0/2
(thrash/near-miss). The 35B is the production local stack for **Python/Go** (0.85 each across
later aggregation). See *Harness bugs & the re-baseline saga* below for why this re-baseline was
necessary and what it invalidated.

### exp-29 — the 80B re-baseline (Qwen3-Coder-Next)
n=3/language: **python 1.00 (beats 35B), go 0.67 (rep2 stalled to the wall), typescript 0.33.**
`retort diagnose` classified the non-completions GENUINE. Doubling the model helps Python but not
Go/TS, and it's ~2× slower. Recorded the model correctly via the `stack_metadata()` fix (no slug
guessing). Verdict at the time: a candidate, not yet recommended.

### exp-30 — more 80B reps on Python/Go
exp-29+30 combined, n=9/language: **python 9/9 = 1.00** (best local Python), **go 6/9 = 0.67** —
the Go stall recurred (2 runs stalled to the 25-min wall, both GENUINE non-termination). Split
recommendation at the time: 80B for Python, 35B for Go. Two harness bugs fixed here: the live
monitor now descends through launcher wrappers; the tool-refusal abort is gated on `wrote_nothing`
so Hermes's benign "N files NOT modified" advisory no longer discards good runs.

### exp-31 — the 80B on the HARD task (brazil)
n=6: **0.00 pass (0/6)** but **mean requirement_coverage 0.83** — the 80B consistently gets ~10/12
capabilities, never all 12. The 35B is 0.25 (3/12), mean 0.79 — lower average but occasionally
nails all 12. `reevaluate --force` re-confirmed every near-miss as genuine. **Local models don't
reliably clear hard tasks (0–25%); hard stays a cloud niche** (Fable 5 = 1.00). The Go stall
recurred here too (task-independent).

### exp-32 — prompt-factor re-test on the 80B
python routine, n=3/prompt: the prompt is a **flat line on the 80B** — neutral/BDD/TDD/**ATDD all
1.00.** Contrast the 35B (exp-19): neutral/BDD 0.67, TDD 0.33, ATDD 0.00. **The methodology lever
bites in proportion to model weakness** — "never ATDD locally" was 35B-specific. General rule now
in the guide: reach for a disciplined methodology only near a model's capability edge, else pick
neutral (cheapest).

### exp-33 — TypeScript on the 80B (at the 0.35 default)
n=6 (combined with exp-29 → n=9): **TS = 0.33 (3/9)** — 2 passes, 1 near-miss, 2 genuine fails,
**1 stall.** Confirmed TS-on-80B unreliable at the default threshold, and — the cross-cutting
finding — the **intermittent stall is NOT Go-specific** (it hangs on TS too). Python is the only
language it never hangs on (21/21). This motivated the compaction-threshold investigation
(exp-34), which later *unlocked* TS at full context (exp-38).

### exp-34 — raising lcm context_threshold 0.35 → 0.7 KILLS the 80B stalls
80B, Go+TS × 3 at `LCM_CONTEXT_THRESHOLD=0.7`: **0 stalls in 6 runs, Go 3/3 = 1.00** (vs ~4 stalls
in 15 runs, Go 0.67 at 0.35). **The intermittent 25-min hang is a compaction artifact** — at 0.35,
lcm compacts live context at ~92K and truncates the agent's working history mid-build, so it loses
the thread and thrashes to the wall; at 0.7 (compact ~183K) it doesn't. TS still 0.33 but now via
genuine near-misses (0.83–0.92), not hangs. Env var verified end-to-end before the grid.

### exp-35 — context_threshold 0.7 PARTLY fixes the 35B's Rust wall
35B Rust × 3 at 0.7: **1/3 — rep1 PASS (the 35B's first-ever Rust pass, reached 113K context),
rep2/rep3 still stalled** (GENUINE). At 0.35 every Rust run thrashed (0.00). So **Rust is not a
pure capability wall** — the 92K compaction was a real cause — but 0.7 is only a *partial* fix on
the 35B (unlike the 80B on Go/TS, 0/6 stalls). The compaction lever's strength is
model/language-dependent; Rust stays → cloud. (Also found: provenance.json recorded a stale
pre-reload sampling value — verify sampling via oMLX `settings.json`, not provenance.)

### exp-36 — 80B Go promoted at context_threshold 0.7
80B Go × 6 at 0.7: 5/6 (one genuine near-miss), 0 stalls. Combined with exp-34 → **Go 8/9 = 0.89
at 0.7, zero stalls** — up from 0.67-with-2-stalls at 0.35, on par with the 35B. The stall fix
holds at scale; the 80B is now local-viable on Go as well as Python at ctx 0.7.

### exp-37 — 80B Python at 0.7 = 1.00 (an anomaly that was serving degradation)
First pass showed Python 4/6 with 2 fast all-zeros fails — traced to **oMLX serving degradation
after ~12h continuous running**, not a 0.7 effect (Python is 21/21 at 0.35 and never reaches the
compaction point). After **restarting oMLX + disk cleanup**, the retried cells passed →
**Python-at-0.7 = 6/6 = 1.00.** Operational lessons shipped: restart oMLX before a run you'll
trust; `retort run` now does a disk preflight; `monitor --watch` follows the run process.

### exp-38 — full 9-language 80B at full context: TypeScript UNLOCKED
All 9 bookshop languages on the 80B at `LCM_CONTEXT_THRESHOLD=0.9` (compact ~236K), n=3 = 27 cells:

| Language | pass | mean req-cov | verdict |
|---|---|---|---|
| python / go / **typescript** | **3/3** | 1.00 | reliable local (**TS newly, was 0.33**) |
| rust | 1/3 | 0.94 | near-misses → cloud |
| java / erlang | 0/3 | 0.25 / 0.19 | near-miss → cloud |
| clojure / csharp / elixir | 0/3 | 0.00 | GENUINE (no working code) → cloud |

**Full context unlocks TypeScript** (0.33 → 3/3): at 0.9 the agent keeps its whole working history
through the longer TS build. Python/Go stay 3/3, so **0.9 is the recommended 80B config.** Rust's
rep2/rep3 were scorer TOOLING false-failures (code compiles, tests pass 100%; reevaluate gave true
0.92 near-misses) — not stalls. Generator gained a per-stack `routine_scope` so the leading-stacks
headline is scoped to a stack's recommended languages (else the niche 0.00s wrongly rank the 80B
below the 35B). **Process lesson: an all-zeros cell on a capable language ⇒ `retort recover` before
believing it** (4 of 17 fails were tooling false-failures).

### exp-39 — hard task is config-invariant (VERIFIED)
Re-ran brazil on the 80B at ctx 0.9, n=3 (python/go): **0/6, same as exp-31 at 0.7.** python mean
0.75 (rep1 0.917 = 11/12, the closest any local run has come; never all 12); go mean 0.22, and go
rep3 **STALLED** — Go *regressed* at 0.9 because full context makes a non-finishing run thrash
longer (the same downside as exp-38 rust). **Full context is strictly a lever for the easy
languages; it does not raise the hard-task ceiling.** The featured 80B hard column uses exp-39
(0.9) for config-purity. 4/6 fails were scorer TOOLING false-failures (recovered via `retort
recover`).

### exp-41 — self-repair ITERATION 2 does not close the 80B's near-misses

Tested whether a *second* dedicated repair pass (seeded with the iter-1 code + a fresh FEEDBACK.md via
`--repair-from exp-38`) closes the last 1–2 requirements on the 80B's near-misses. Design: rust/java/
erlang × `prompt=repair` × m80 × n=3 (rust rep1 skipped — already 1.0 in exp-38). Post-`recover` (3 of
6 fails were scorer TOOLING false-zeros; the diagnose caught them):

| lang | exp-38 baseline (post-iter-1) | iter-2 repaired req_cov | verdict |
|---|---|---|---|
| **rust** | 0.9167 (11/12) | 0.917, 0.833 | **no gain** — the headline near-miss did NOT close |
| **erlang** | 0.3333 | 0.333, 0.333 | **no change** |
| **java** | 0.75 | 0.917 (rep1) | **+1 req** — the only lift; still <1.0 |

**Headline: iteration-2 self-repair is not a reliable lever.** The most-likely-to-flip cell (Rust at
0.9167) stayed there — a second pass reproduces the same near-miss rather than closing the final
requirement, so **Rust does not become locally viable on the 80B** (stays cloud). Erlang flat. The one
positive is java 0.75→0.92 (repair closed ~1 req on a lower-starting-point cell), but nothing reached
1.0. **Interpretation:** the *default inline* second-chance (iteration-1, which already runs on every
failing cell) captures essentially all the repairable gain; a dedicated iteration-2 mostly re-derives
the same result. **Caveat:** 3 cells (erlang rep3, java rep2/rep3) were INTERRUPTED at ~23 s — a
mid-run hermes/oMLX hiccup, not scored — so java's iter-2 picture is one rep, not three; a
`--resume --retry-failed` re-run would complete it, but wouldn't change the Rust/Erlang verdict.

### exp-43 — C / C++ / Objective-C / Swift exploration (cloud vs local 80B)

First run on the **systems + Apple** tier: `language{c, cpp, objc, swift} × model{Opus 4.8 cloud,
Qwen3-Coder-Next 80B local @ ctx 0.9} × bookshop × n=1` = 8 cells. The point was a first
cloud-vs-local read on four languages new to the harness — and, as much, to *harden the harness* for
them.

**Result (after `retort recover` with all harness fixes applied — req-coverage / spec-gate):**

| lang | Opus 4.8 (cloud) | Qwen 80B (local) |
|---|---|---|
| **c**   | ReqCov **1.0** ✓ | ReqCov **1.0** ✓ — **full pass** (cq 1.00, cov 1.00) |
| **cpp** | ReqCov 1.0 ✓ | ReqCov **0.83** — near-miss (cq 0.93, ~5/6 requirements; a repair candidate like Rust) |
| **objc**| ReqCov 1.0 ✓ | fail — wrote 1134 loc ObjC but **no build system / tests** (genuine incomplete) |
| **swift**| ReqCov 1.0 ✓ | fail — real SwiftPM/Vapor project, build/test didn't pass (genuine) |

**Headline:** the **frontier sweeps 4/4**; the **80B fully implements the C bookshop (ReqCov 1.0)**
and near-misses C++ (0.83) — much stronger on the systems tier than the *raw* run suggested, and
better than it does on several "niche" languages. ObjC/Swift are genuine incompletes (no runnable
tests / a broken Vapor build). So the systems-tier gap is **C/C++ are locally viable-to-close; the
Apple frameworks are not yet**.

**⚠️ The number that moved most was a HARNESS bug, not the model.** The raw run scored local-C
**0.00**; `retort recover` (with the new server-reaping fix) flipped it to **1.00**. The 80B's C was
*always* correct — its integration test backgrounded a server that leaked and squatted port 8765, so
the retry and scorer hit "address already in use" and false-failed working code. Six harness bugs in
total surfaced and were fixed *before* any conclusion was drawn (below); the recovered numbers above
are the honest result. Textbook "suspect the harness before the model": publishing the raw run would
have claimed "the 80B can't write C," which is flatly false.

**The harness hardening — the real yield of the run** (all fixed + regression-tested):
1. **hermes not on PATH** → all 4 local cells crashed at 0.0s → `serving.hermes_bin` + a new
   **local-agent binary preflight** (`retort run` now warns up front instead of crashing every cell).
2. **C has no canonical test format** — three real bookshops used three formats (TAP, `N checks, M
   failures`, bare names) → make the **test-command exit code the universal pass signal** in
   `_native_coverage`, plus TAP + broadened summary patterns.
3. **Swift 6 uses Swift Testing** (`@Suite`/`@Test`), not XCTest → added its patterns + a `swift test`
   exit-code fallback + a 900s timeout (SwiftPM/Vapor builds are slow).
4. **DEVELOPER_DIR** auto-resolution so Swift/ObjC XCTest works when `xcode-select` points at the CLT.
5. **`.build` (SwiftPM vendored deps) wasn't skipped** → swift loc inflated ~1000× (834K vs ~200) →
   added to `SKIP_PARTS`.
6. **`retort monitor --watch`** exited immediately / hid the running cell for `cd <exp> && retort run`
   launches → detect the run process by **cwd**, not just argv.
7. **Leaked server processes** (the big one) — a model's integration test backgrounds a real server
   that outlives the test command, keeps LISTENing, and false-fails the retry + later cells with
   "address already in use" → `_run_reaped` runs every test command in its own process group and
   SIGKILLs the group afterward (temp-file output + `wait()`, since a backgrounded server holds the
   stdout pipe open and blocks `communicate()`). This is what flipped local-C 0.00 → 1.00 on recover.

Full scorer support (build/test/coverage/lint) for c/cpp/objc/swift landed here — see the README
toolchain table. Remaining follow-up: give ObjC/Swift-local a fair shot — the 80B produced ObjC
source with no build system and a Vapor Swift app that won't build in-env; a lighter task variant or
a build-scaffold nudge would separate "can't" from "didn't scaffold."

### exp-44 — Graphify tooling factor on a modify-existing Python task (frontier arm)

First run of the **tooling: graphify** factor (a pre-built code knowledge graph) on the new
**modify-existing** task `py-catalog-reservations` (add a reservations feature to a seeded
catalog/ library; scored on req-coverage of the new capability AND a no_regression gate that the
seed's existing suite still passes). Design: `tooling{none, beads, graphify} × Opus 4.8 × n=3` = 9
cells, cloud-first to isolate the tooling effect from local-capability noise.

**Result — tooling is a NO-OP on correctness here; it only costs time:**

| tooling | req_cov | no_regression | code_quality | mean duration |
|---|---|---|---|---|
| **none**     | **1.0** | 1.0 | 0.833 | **79 s** |
| **beads**    | **1.0** | 1.0 | 0.833 | 132 s (**+67%**) |
| **graphify** | **1.0** | 1.0 | 0.833 | 86 s (+9%) |

All three sweep 3/3 at perfect req-coverage and no-regression. **beads actively costs 67% more wall
time** (the issue-tracking loop) for zero correctness gain; **graphify's graph-build + consultation
adds ~9%** and also changes nothing. This is the same shape as the prompt blog's finding, now for
*tooling*: **on a strong model + an easy task, tooling is a lever only in proportion to model
weakness — here, zero.** The catalog seed is ~5 modules / ~200 lines, which a frontier model
navigates without a map.

**This is the control, not the headline.** Graphify's value proposition is comprehending a *large*
existing codebase, so a clean null on a *small* one is exactly what predicts where it *should* bite.
The plumbing itself is validated: the consultation smoke confirmed Opus genuinely used the graph (4×
GRAPH_REPORT.md reads + `graphify explain`/`query`/`path`), so this null is "tooling didn't help," not
"tooling was ignored." New reusable machinery landed here: the `tooling: graphify` capability, the
`no_regression` scorer, and a seed-based modify-existing task type (`seed/` → support_dir).

### exp-45 — Graphify tooling on the LOCAL 80B (the weaker-model arm)

Same design as exp-44 (`tooling{none,beads,graphify} × catalog × n=3`) but on the local
**Qwen3-Coder-Next 80B** — the "does a weaker model need the map?" half. **Result: identical null —
all three tooling levels 1.0 req_cov + 1.0 no_regression** (graphify 170 s ≈ none 181 s; beads +43 %).
The 80B solves this small modify-existing task cleanly unaided, just like Opus.

**✅ Consultation caveat RESOLVED (2026-07-24).** Initially the local null was ambiguous — Hermes
writes only a minimal ~11-line stdout with no tool-call log, so grepping the transcript found nothing
and we couldn't tell "consulted-but-didn't-need-it" from "ignored-it." But Hermes DOES persist the
full transcript in its SQLite session store, keyed by the `session_id` in `.hermes_usage.json`. A new
`_export_hermes_session` (writes `_hermes_session.jsonl` after each Hermes run) + a cross-agent
`agent_consulted()` detector make it verifiable — and, exported retroactively for exp-45, **all three
graphify cells DID consult the graph** (95–115 tool_call refs, `GRAPH_REPORT.md` reads each). So the
80B null is genuinely **"used the graph, didn't help,"** exactly like Opus — not a logging artifact.
This unblocks the funkygibbon large-repo arm, where "did the agent actually use the graph?" is the
whole question.

**Combined §1 conclusion (exp-44 + exp-45):** on a *small* modify-existing task, tooling
(none/beads/graphify) is a no-op on correctness for **both** the frontier and the local 80B — a
~200-line seed is navigable without a map, and beads only adds wall-time. The real test of Graphify's
value stays the **large-repo** arm (funkygibbon-port / the-goodies ~30K lines), where navigation is
the actual bottleneck.

### exp-55 — Terra vs Opus 5 at matched thinking levels: 4× to 40× for the same result

The first **cross-vendor, matched-effort** comparison. GPT-5.6's tiers price onto the Claude ladder
(Luna↔Sonnet, **Terra↔Opus**, Sol↔Fable), and Opus is the optimal Claude pick in most cells, so Terra
is its price-peer. `{gpt-5.6-terra, claude-opus-5} × {low, medium, high, xhigh, max} × {python, go} ×
n=2` on bookshop = 40 runs, judged by opus-4.8. **40/40 completed, every cell 1.00.**

| effort | Terra | Opus 5 | ratio | Terra time | Opus 5 time |
|---|---:|---:|---:|---:|---:|
| low | \$0.19 | \$0.81 | 4.3× | 112 s | 136 s |
| medium | \$0.15 | \$1.15 | 7.5× | 105 s | 222 s |
| high | \$0.18 | \$1.84 | 10.4× | 132 s | 401 s |
| xhigh | \$0.22 | \$4.63 | 20.7× | 169 s | 909 s |
| **max** | **\$0.35** | **\$14.21** | **40.1×** | 254 s | 1669 s |

**Terra's most expensive setting is still half the price of Opus 5's cheapest** (\$0.35 vs \$0.81),
and 40× cheaper at matched `max` — for an identical, independently-verified 1.00. Total experiment
cost: \$80.67, of which Opus 5 at `max` alone is a third.

**The mechanism is in the step counts, and it is the real finding.** Terra's agent steps stay
**flat across the entire dial — 10 to 19** regardless of setting. Opus 5's **explode: 15 → 23 → 22 →
43 → 140 turns.**

So the dial does structurally different things in the two systems. On Opus 5 it buys **more agentic
iteration**, which triggers the n²-ish cache-read growth documented in
[versions-blog](../versions-blog.md) — hence \$14.21 and 28 minutes for a CRUD API. On Terra it
appears to buy **deeper reasoning inside a roughly constant number of steps**, so cost rises ~2×
rather than ~18×. That is why the ratio *widens* with effort instead of holding at the ~2.4× the
per-token rates alone imply: roughly half the gap is pricing, half is token volume driven by turns.

**Why effort had to be set explicitly.** `default` is not a shared operating point — Claude's sits
near `high`, Terra's is `medium`, Sol's is `low`. Comparing defaults would have compared two vendors'
product decisions rather than two models, and would have shown a muddled ~9× instead of the clean
4×→40× interaction.

**Two plumbing bugs were fixed first, either of which would have invalidated the sweep:** `xhigh` was
missing from retort's effort levels (so exp-49's "five-level" sweep had actually skipped a real
level), and **codex ignored the effort factor entirely** — it has no `--effort` flag, the level is a
config key, so every codex cell would have run at the model's default while the design claimed to
sweep it. Now `-c model_reasoning_effort=<level>`, verified live because the API *rejects* an invalid
value.

*Caveats:* n=2 per cell (n=4 pooled across languages), bookshop only. Go's Opus 5 `max` came in
*below* its `xhigh` — non-monotonic, and a reminder that single cells are soft. Terra's cost rests on
a **92% cache-hit rate**; without the cached-input discount it would be ~3.3× higher, and that hit
rate is partly an artifact of retort running many cells behind an identical prompt prefix. Codex
reports no per-request context, so peak-context is blank for those cells — see the notes in
`_parse_codex_usage`.

### exp-56 — Terra clears every remaining language, both tasks, for \$7.44

The gap-fill for exp-55: `gpt-5.6-terra` via codex at **default effort** (its own default, medium),
1 replicate, across the nine languages Terra had never been run on, on **both** tasks. Judge held at
opus-4.8.

**18/18 at `requirement_coverage` 1.00 as originally run. Total spend: \$7.44.**

**Corrected 2026-08-17 (M1 review).** That 18/18 was accurate for the design as run, which
DELIBERATELY excluded swift and objc — `xcode-select` pointed at CommandLineTools, so either would
have scored a harness false zero. After the Xcode fix those four arms were added via `--resume`, and
the experiment now stands at **21 of 22**:

| | result |
|---|---|
| bookshop | 11/11 |
| brazil | 10/11 — **objc fails the MECHANICAL gate** (`tests did not run, test_coverage=0`) |

The headline "clears every remaining language, both tasks" is therefore true of bookshop and of ten
of eleven brazil languages, not of all of them. **The objc failure is not a Terra capability wall
and should not be read as one:** exp-46 scored objc 1.00 on this same task with Opus 5, so the
language and its scorer both work here. It is an unexplained mechanical-gate failure in this cell
and wants `retort diagnose`, not a conclusion.

| language | bookshop | brazil |
|---|---:|---:|
| typescript | 1.00 · \$0.22 | 1.00 · \$0.15 * |
| rust | 1.00 · \$0.14 | 1.00 · \$0.37 |
| java | 1.00 · \$0.38 | 1.00 · \$0.49 |
| clojure | 1.00 · \$0.33 | 1.00 · \$0.57 |
| erlang | 1.00 · \$0.34 | 1.00 · \$0.49 |
| elixir | 1.00 · \$0.42 | 1.00 · \$0.67 |
| csharp | 1.00 · \$0.26 | 1.00 · \$1.36 |
| c | 1.00 · \$0.26 | 1.00 · \$0.40 |
| cpp | 1.00 · \$0.26 | 1.00 · \$0.33 |

\* typescript/brazil passed on the **self-repair second chance** — the first attempt scored 0.9167
(11 of 12 requirements) and the repair closed it. Every other cell passed first time.

Put beside exp-46, where Opus 5 also went 13/13 on both tasks: Opus 5 spent **\$2.55–\$39.05 per
brazil cell**; Terra's dearest here is **\$1.36**. Clojure, C#, Elixir and Erlang — the languages
that wall the local 80B at 0.00 — are cleared for well under a dollar apiece.

**Effort was deliberately not swept.** exp-55 measured the dial as near-inert on Terra (\$0.12–\$0.29
across all five levels, every cell 1.00), so a 9 × 5 sweep would have re-measured a known flat
factor. `default` is what a user actually gets.

**Two scorer bugs surfaced, and both were false zeros on green code** — the pattern this project
keeps paying for. Neither was a model failure:

1. **typescript/bookshop scored 0.00 on every response.** The agent used Node's *built-in* runner
   with zero dependencies. The `node --test` branch matched and the tests ran; only the summary went
   unread, because the pattern accepted TAP's `# pass 7` while Node 26 emits its default spec
   reporter's `ℹ pass 3`. Verified by hand: 3/3 pass, exit 0. Pattern now takes both markers.
2. **csharp/brazil scored 0.00.** The agent shipped `App.csproj` + `App.Tests.csproj` at the root
   with no `.sln`, so a bare `dotnet test` exits on **MSB1011** ("more than one project or solution
   file") *before running anything*. The scorer already had an explicit-test-project path but only
   used it when the root held **no** project — an ambiguous root fails exactly like an empty one.
   Verified by hand: 5/5 pass. Both cells rescored and re-judged (ReqCov 1.0), with regression tests.

**swift and objc were excluded, and that was a harness call, not a result.** Full Xcode is installed
but `xcode-select` points at CommandLineTools, so `xcodebuild` errors and a minimal SwiftPM package
fails with "no such module 'XCTest'" (reproduced before launch). Either would have scored a false
zero indistinguishable from a capability wall. They need
`sudo xcode-select -s /Applications/Xcode.app/Contents/Developer` and then 4 runs via `--resume`.

*Caveats:* n=1 per cell. The two recovered cells were re-judged with `--eval-model opus-4.8`
explicitly — `retort reevaluate` otherwise falls back to the CLI's default judge, which would have
graded them under a different model than the other 16.

### exp-57 — the first correctness gate, and 3 perfect checklists that are wrong

**gpt-5.6-luna × brazil × {python, go} × n=3**, judge opus-4.8, **\$1.01 / 17 min**. The first
experiment to run the new `factual_accuracy` gate, which starts the finished server and checks two
externally-verifiable facts about the 2019 Série A (Flamengo 28W-6D-4L, all 20 clubs) — both stated
in the task's own worked example.

**2 of 6 pass. Five of six scored `requirement_coverage` 1.00, and three of those ship a
demonstrably wrong 2019 table** — clean passes under the old gates.

| lang | rep | req_cov | factual | defect |
|---|---|---|---|---|
| python | 2 | 1.00 | 1.00 | — |
| go | 2 | 1.00 | 1.00 | — |
| go | 1 | 1.00 | 0.50 | **76 played, 180 points** — exactly double 38/90: the five overlapping match files concatenated without dedup |
| python | 1,3 | 1.00 | 0.50 | `Athletico Paranaense` 27 + `Atletico Paranaense` 11 = 38 — one club split across two spellings, giving a 21-club division |
| go | 3 | 0.92 | 0.00 | 223-row "standings"; Athletico Paranaense split FOUR ways (`Atletico Paranaense` 46, `Atletico-PR` 38, `Athletico Paranaense - PR` 8, `Athletico` 8); no competition filter, so it cannot produce the spec's own worked example |

Every one of these implements the checklist, returns a table, and satisfies the accounting identity
`matches == wins+draws+losses` — within each fragment. That is exactly why the pinned checklist
cannot see it: it asks whether a capability exists, never whether its numbers are right.

**The dominant defect is name normalisation, not deduplication.** §0 predicted double-counting from
one run's log; only one cell shows it. Three show a club's season split across spellings the loader
never canonicalised — the hazard the task text explicitly warns about (`São Paulo-SP` vs
`Sao Paulo`). One run wrote a perfectly good normaliser and then keyed its standings map on the raw
string.

**Harness cost of getting here: 6 bugs, every one of which failed CORRECT work.** Four in the
scorer's own parsing (literal "38" lookup reading the points column; counting table-shaped lines and
catching a relegation-summary line as a 21st club; one name token per club; single-line JSON output
collapsing to one row), and two outside it — `go build -o X .` emitting a package ARCHIVE at mode
0644 for the idiomatic `cmd/<name>/main.go` layout while exiting 0, and a tool schema declaring
`required: ["season"]` with no `properties` block, so the probe never asked for 2019 and was
answered with all-time standings. The uncorrected run recorded 0/6; the truth is 2/6.

**Two gate-plumbing bugs found the same day, both of which silently un-did the gate:**
`factual_failed` drove `run_ok` — the console verdict and the `rep<N>-failed` archive name — but was
omitted from the argument that sets the stored DB status, so a failing run was recorded `completed`
and every downstream consumer saw a pass. And `retort rescore` reclassified on `test_coverage`
alone, flipping all six runs back to `completed RECOVERED`. A recovery path that resurrects runs a
gate rejected is worse than no recovery path.

**Standing caveat:** pass/fail now answers a different question than it did for the 284 pre-gate
brazil runs. `REQUIREMENTS.json` is untouched, so `requirement_coverage` still pools; any write-up
that pools *pass-proportions* across that boundary must say so.


### exp-58 — GPT-5.6 Sol, and the gap the checklist hides

**`gpt-5.6-sol` × brazil × {python, go, rust, typescript} × n=3**, its own default effort,
judge opus-4.8, **\$27.97 / ~75 min**. Sol is the new frontier Codex model
(`models_cache.json`, 2026-08-12: *"Latest frontier agentic coding model"*); master.db had only
terra and luna.

**10 of 12 pass with facts checked. 11 of 12 pass the checklist alone.** Head-to-head on the hard
task, same gate, same judge:

| model | n | checklist only | with facts |
|---|---:|---:|---:|
| gpt-5.6-luna | 6 | 0.83 | **0.33** |
| gpt-5.6-sol | 12 | 0.92 | **0.83** |

**The checklist barely separates these models; correctness separates them 2.5x.** That is the
clearest evidence yet for §0's premise — `requirement_coverage` measures whether a capability exists,
and on a task where the data is messy, existence and correctness diverge sharply for the weaker
model.

**Sol's two genuine failures are both worth naming:**
- **python rep3** declares `mcp>=1.28,<3` and uses `@server.list_tools()`, which exists in mcp 1.x
  and was **removed in 2.0**. Its own manifest specifies a version its own code cannot run against:
  install it as shipped and it crashes on start-up. Verified directly — `Server.list_tools` is
  present in 1.29.0, absent in 2.0.0.
- **typescript rep1** reports Flamengo at 55 played / 37 wins and splits Athletico across four rows.
  It also missed the checklist (0.92), so it was the one cell the old gate would have caught anyway.

**Cost and speed, versus terra:** sol runs **\$2.33/cell and 7.7 min median** against terra's
\$0.77 and 457 s on the same task — roughly 3x the price for +0.05 checklist reliability. Seven of
twelve cells needed the self-repair second chance (`ok*`, half credit).

**Two settings recorded because they are NOT comparable across models:** sol's own default reasoning
level is **`low`**, terra's is `medium` — "default effort" is not one setting. And a **new effort
level `ultra`** exists above `max` on sol/terra/luna, which exp-55's sweep never saw. Both queued.

**Harness cost: 2 more parser fixes, both failing CORRECT work** — a structured row whose JSON keys
are alphabetical (so the consecutive-`[28,6,4]` check missed a perfect answer), and a response that
puts a text preamble before pretty-printed JSON (parsing neither as JSON nor line-wise). The
uncorrected run recorded 8/12; the truth is 10/12. That makes **eight distinct output shapes** this
scorer has had to learn across two experiments — the format diversity across implementations of one
specification is itself a finding.


### exp-59 — `ultra`: 9.7x the cost, 8x the time, and nothing to show for it

**`gpt-5.6-terra` @ `ultra` × brazil × {python, go} × n=3**, judge opus-4.8, **\$22.80 / ~3.1 h**.
A sixth reasoning level exists on Sol/Terra/Luna above `max`. exp-49 and exp-55 both swept low..max
and stopped — not by choice: the codex launch path accepted `ultra` through an ad-hoc exception while
the only named list ended at `max`. **A gap nothing names is a gap nobody sees.**

**6 of 6 pass, on both the checklist and the factual gate.** So does every level below it. The
completed sweep, terra on brazil, python and go:

| effort | n | checklist | avg cost | avg minutes |
|---|---:|---:|---:|---:|
| low | 2 | 1.00 | \$0.39 | 3.9 |
| medium | 2 | 1.00 | \$0.39 | 4.0 |
| high | 2 | 1.00 | \$0.50 | 5.8 |
| xhigh | 2 | 1.00 | \$1.25 | 13.2 |
| max | 2 | 1.00 | \$2.77 | 25.0 |
| **ultra** | 6 | **1.00** | **\$3.80** | **31.1** |

**Reliability is flat across the entire dial while cost rises 9.7x and wall-clock 8x.** One `ultra`
cell took **50.6 minutes** and \$7.52 to reach the same 1.00 that `low` reached in 3.9 minutes for
\$0.39. This is exp-49's "4x cost lever that buys nothing on routine work" extended to the hard task
and to a tier the vendor added after that conclusion was drawn.

**Two of six `ultra` cells still needed the self-repair second chance** (half credit), which `low`
and `medium` did not — so the extra reasoning did not even buy first-attempt reliability.

**`ultra` is the only level in this table whose answers were checked.** exp-55's cells predate the
factual gate, so their `factual_accuracy` is NULL and they pass it by construction. The honest
comparison is on `requirement_coverage`, which pools cleanly and is what the table reports;
`ultra`'s own factual score is 1.00 on all 6. What is NOT established is whether the lower levels
would also answer correctly — that is a re-run, not an inference, and the flat checklist result makes
it a low-priority one.

**Caveat on n.** The low..max rows are n=2 each (exp-55, python+go, one replicate per language);
`ultra` is n=6. A flat line across six levels is still the cleanest reading, but the lower rows are
thin and a single failure would move them a lot.

**Harness fix that came with it:** `ultra` is now a named level —
`CODEX_ONLY_EFFORT_LEVELS = ("ultra",)`, with `CODEX_EFFORT_LEVELS` composing it — instead of an
`and effort != "ultra"` exception buried in the launch path. `CROSS_VENDOR_EFFORT_LEVELS` still
excludes it: Claude has no counterpart, so it is not a like-for-like operating point.


### exp-55b — the same sweep on the HARD task: 28× the cost, and the gap the pass metric hides

The brazil half of exp-55: `{gpt-5.6-terra, claude-opus-5} × {low, medium, high, xhigh, max} ×
{python, go} × n=1` = 20 runs, judge held at opus-4.8. **20/20 completed, every cell 1.00** — so on
the 12-capability MCP task, at every thinking level, in both languages, both models fully implement
the spec.

| | Terra | Opus 5 | ratio |
|---|---:|---:|---:|
| total cost, 10 cells | **\$10.58** | **\$296.08** | **28×** |
| total wall clock | 1.7 h | 7.6 h | 4.5× |
| cheapest passing cell | \$0.31 (python, high) | \$7.03 (go, low) | 23× |
| dearest passing cell | \$3.36 (go, max) | **\$85.45** (go, max) | 25× |

That \$85.45 / 98-minute run is **the most expensive single run this project has recorded**, and the
`low` cell of the same stack passed the identical checklist in 16 minutes for \$7.03.

**The finding that matters is what `requirement_coverage` cannot see.** All 20 cells are 1.00, but
the mechanical scorers are not equal:

| | `test_coverage` | range |
|---|---:|---|
| Opus 5, python | **0.98** | 0.95–1.00 |
| Terra, python | 0.82 | 0.69–0.88 |
| Opus 5, go | **0.88** | 0.86–0.90 |
| Terra, go | 0.56 | **0.27**–0.66 |

Opus ships materially better-tested code on the hard task — on Go it is 0.88 against Terra's 0.56,
with one Terra cell at **0.27**. So "Terra matches Opus at 1/28th the cost" is true *of spec
conformance* and false of test depth. The pinned checklist asks whether each capability exists, and
a thinly-tested implementation answers yes. Anyone reading the cost ratio as "same result" is reading
one column of four. (`code_quality` and `maintainability` are near-identical between them, so the
gap is specifically in testing, not in the code.)

**Effort still buys nothing on the pass metric here** — 1.00 at `low` and 1.00 at `max`, for 8× the
money. Behavioural detail of what Opus does with the extra time is in
[levels-blog](../levels-blog.md); briefly, the hard task is revision-heavy at *every* level
(Edit:Write > 0.9 even at `low`), unlike the routine task where writing dominates until `max`.

*Caveats:* n=1 per cell — these are single observations, and this project has reversed n=1 results
before. **One cell has no cost at all:** Opus 5 / go / `medium` completed and scored 1.00, but its
agent log was never written, so `_cost_usd` is NULL and tokens read 0 — the \$296.08 is a **lower
bound**, and the missing telemetry is filed as a harness bug (a completed run with no usage data
should fail loudly, because a missing cost and a free run are indistinguishable downstream). The
first resume attempt also crashed 3 cells in <1 s on `Not logged in` after the credential store was
blanked; those rows were re-run, not recorded.

### exp-53 — Codex joins the board, and is an order of magnitude cheaper

The first OpenAI-lineage agent in this corpus. Every cloud result before this was Claude (plus one
Gemini scaffold), so "which stack should I use" had never been answerable outside one vendor.
`codex exec` × `gpt-5.6-luna` × bookshop × {python, go, typescript} × n=3, prompt=neutral, judged by
**opus-4.8** — the same judge as every other experiment here, so the numbers pool.

| language | n | pass | cost | time | tokens |
|---|---:|---:|---:|---:|---:|
| **python** | 3 | **1.00** | **\$0.062** | 145 s | 171 K |
| **go** | 3 | **1.00** | **\$0.084** | 127 s | 245 K |
| typescript | 3 | 0.00 | \$0.116 | 186 s | 408 K |

**On the same python cell: Opus 4.8 \$0.67, Fable 5 \$1.24, Opus 5 \$2.27 — all also 1.00.** Codex
reaches the same verified result for roughly **11× less than Opus 4.8 and 37× less than Opus 5**.
That is the largest cost gap in the corpus, and it is n=3 on one routine task — a starting point, not
a verdict.

**That price only exists because of a fix made the same day.** A ChatGPT subscription reports no
per-run cost, so before `retort.pricing` landed Codex would have recorded **\$0** — and
`per_language_routing` picks the cheapest qualifying stack, so it would have won every recommendation
it qualified for on a number nobody measured. Cost here is list-price-per-token, the same basis
Claude's CLI reports (and does not bill on a Max plan).

**TypeScript 0.00 is a GENUINE failure, and the reasoning matters.** All three runs chose
`better-sqlite3`, which will not build under this machine's Node 26; `npm install` is all-or-nothing,
so `tsx` never installed either and the suite never ran. The tempting reading is "environment
incompatibility, not the model's fault" — **and the transcript refutes it.** The agent ran:

```
npm test                       -> sh: tsx: command not found
npm install                    -> (failed, node-gyp)
npm run build                  -> sh: tsc: command not found
npm install --ignore-scripts …
```

It watched its own suite fail, attempted the same workaround the scorer now uses, and finished
anyway — on a **repair** attempt where it had already been told it failed. An agent executing in the
playpen can inspect the target machine. Choosing a dependency that does not build there and shipping
untested code is a model failure, and the same model passed python and go on the same machine.

*(The scorer now retries `npm install --ignore-scripts` when a full install fails. That is a
diagnostic aid — it turns an opaque zero into "Could not locate the bindings file" — not an excuse
for the run.)*

**Three integration bugs were found first, each only visible by running the real CLI** (see PR #45's
review thread): the telemetry parser was written to an event shape `codex exec --json` does not emit
(returned 0 tokens / 0 turns on real output); `output_tokens` and `input_tokens` were double-counted
against their own subsets (~490 % cost inflation); and Codex's `turn.completed` fires **once per exec
invocation**, not per agent step, so recording it as `num_turns` would have put Codex at the bottom
of the turn axis and made it look radically more efficient than every measured stack. `num_turns` is
deliberately absent for Codex; `codex_items` / `codex_exec_turns` carry the data under honest names.

*Caveats:* n=3, one task, one tier at its default reasoning level. GPT-5.6 ships three tiers
(Sol/Terra/Luna) each with its own effort dial, so this measures one point in a 3 × 5 grid. Also
`gpt-5.x-codex` model ids are **API-key-only** — on a ChatGPT plan they 400; the usable set is in
`~/.codex/models_cache.json`.

### exp-50 — the local hard-task wall is real for unattended runs, and breachable with feedback

Re-ran exp-39 unchanged except for the turn cap: `Qwen3-Coder-Next 80B × brazil-bench ×
{python, go} × n=3`, ctx 0.9, 120-min wall. 6/6 completed.

| language | rep1 | rep2 | rep3 |
|---|---|---|---|
| python | **1.00** (51 turns) | **1.00** (34) | 0.9167 (27) |
| go | **1.00** (56 turns) | 0.8333 (57) | 0.8333 (28) |

**3 of 6 runs fully implemented the hard task** — against exp-31/39's **0 of 12**. The 80B *can* do
brazil-bench, which the published "config-invariant capability wall" said it never does.

**But every single pass came on the self-repair SECOND attempt.** All six runs carry
`_second_try=1.0`: each failed its first unattended pass and was re-seeded with its own code plus the
evaluation feedback. **First-attempt, unattended: 0/6 — exactly exp-39's result.** Since retort counts a
second-try pass at half credit, the pass-proportion is **0.25**, not 0.50.

So the correct reading is narrow and more interesting than either extreme: **the 80B reliably reaches
~11 of 12 capabilities and cannot close the last one on its own, but given its own output and a
specific critique it closes it about half the time.** That is a claim about feedback loops, not raw
capability, and it connects directly to exp-41's self-repair work. "Hard tasks → cloud" stands for
unattended use; a local stack with a repair loop is a genuinely different proposition.

**⚠️ THE PREMISE OF THIS EXPERIMENT WAS WRONG, and the write-up is kept honest about it.** It was
launched on the theory that a 30-turn Hermes cap had been truncating exp-39. That theory came from
reading archived `api_calls` as **3 per turn**, making "90 api_calls" look like 3 × the cap. exp-50
records `api_calls` **and** `_turns` for the same runs and they are **1:1** (python 51 = 51, go 56 =
56). So exp-39's runs took 32–90 turns — *above* the supposed cap — and none hit the 60-minute wall
(longest 3016 s). **Nothing truncated exp-39; it fell short on merit.** The remaining explanation for
exp-50's passes is the serving stack having moved (oMLX 0.5.0rc1) or ordinary variance around a
threshold the model already sat on. The `max_turns` plumbing fix stands on its own — retort should not
silently disagree with its own declared config — it just isn't what this experiment measured.

*Method note:* this is the fourth time in this project that a single early run pointed one way and the
replicates pointed another. The first two cells here were both 1.00 and read as a clean overturn; at
n=6 the honest number is 0.25.

### exp-49 — thinking level: a 4× cost lever that buys nothing on routine work

The first experiment to treat **thinking level** (`claude --effort`) as a factor. Every result this
project had published ran at whatever the CLI chose by default, unrecorded — a confound sitting on
[versions-blog](../versions-blog.md)'s central claim that newer models take more turns. Design:
`{Opus 4.7, 4.8, Fable 5, Opus 5} × {default, low, medium, high, max}` + a `4.8-fast` serving control,
all on `python × bookshop × neutral`, **n=3 → 63 runs. 63/63 completed, 0 failures.**

**Headline 1 — effort is a large cost lever and a zero reliability lever.**

| effort | turns | tokens | cost | seconds | **pass** | n |
|---|---:|---:|---:|---:|---:|---:|
| **low** | **10.3** | **277 K** | **\$0.71** | **75** | **1.00** | 12 |
| medium | 12.4 | 340 K | \$0.84 | 95 | **1.00** | 12 |
| *default (CLI's own choice)* | 15.3 | 430 K | \$0.94 | 135 | **1.00** | 15 |
| high | 17.4 | 571 K | \$1.08 | 180 | **1.00** | 12 |
| max | 21.7 | 995 K | \$2.90 | 462 | **1.00** | 12 |

low → max costs **2.1× the turns, 3.6× the tokens, 4.1× the money and 6.2× the wall-clock** — for an
**identical 1.00**. Every one of the 62 telemetry-bearing runs passed, at every level, on every model.
**On routine work the thinking knob is pure expense.** Even against the CLI default, `low` is ~25%
cheaper and ~45% faster with no measured reliability cost — and the default is *not* the cheapest
setting, it sits between `medium` and `high`.

**Headline 2 — the version "progression" was mostly an artifact of one old experiment.**
versions-blog described a smooth climb: Fable 5 10.7 → Opus 4.8 17.3 → Opus 5 36.0 turns. Measured
**in-batch at default effort**, three generations are indistinguishable and only Opus 5 moves:

| model | in-batch turns (n=3) | published | ratio | source of the published figure |
|---|---:|---:|---:|---|
| Opus 4.8-fast | 11.5 | 11.3 | **1.02×** | exp-7 |
| Fable 5 | 13.0 | 10.7 | 1.21× | exp-10 |
| Opus 5 | 31.0 | 36.0 | **0.86×** | exp-46 |
| **Opus 4.7** | **10.3** | 17.2 | **0.60×** | **exp-6** |
| **Opus 4.8** | **9.3** | 17.3 | **0.54×** | **exp-6** |

Three of five replicate within ~15%. **The two that do not are both from exp-6**, the oldest source —
so this is not general noise but something specific to that experiment's harness era. Corrected, the
finding is sharper than the original: **Opus 4.7, 4.8 and Fable 5 all sit around 9–13 turns; Opus 5
alone takes ~2.7×.** The "gradual climb across versions" was exp-6's inflated middle.

**Headline 3 — effort and version interact; Opus 5 amplifies the knob.** low → max multiplies turns by
1.9× (4.7), 1.5× (4.8) and 1.7× (Fable 5) — but **2.8× for Opus 5** (15.7 → 43.7), and its cost goes
**\$0.75 → \$6.75, a 9× swing**, with wall-clock 114 s → 1110 s. The most expensive model is also the
one most sensitive to the most expensive setting.

**A retraction this experiment forced on itself.** The preliminary smoke cell that motivated the whole
run measured Opus 4.8 × max at **33 turns / 1.62 M tokens**, which was published as "thinking level
alone reproduces most of the cross-version turn gap." In-batch the same cell came in at **14, 18 and 14
turns (mean 15.3)**. The claim was wrong and is retracted in all four documents that carried it. Note
the smoke cell was run *concurrently with exp-48* — a violation of the one-experiment-at-a-time rule —
and its 33 sits far outside the in-batch range, which is suggestive but not proof of contamination.

**A harness bug this experiment exposed.** `retort aggregate` promoted a **hardcoded** list of factors
into `master.db`, so all 63 runs aggregated with `effort` **silently dropped** — recorded in the
experiment's own `retort.db`, absent from `master.db`, no error raised. Every cross-experiment analysis
of the new factor would have been impossible, and nothing would have said so. Fixed: `FACTORS` now
includes `effort`/`agent`/`stack`, and `unknown_factors()` reports any factor key present in the data
with no column, which `aggregate` prints as a warning. Three regression tests.

**The local half (6 runs) — and the local stacks finally get onto the turn axis.** Historical Hermes
runs recorded no turn count at all, so [versions-blog](../versions-blog.md) could only compare local to
cloud by *profile shape* (tokens and seconds). Measured directly:

| stack | n | turns | tokens | seconds | coverage |
|---|---:|---:|---:|---:|---:|
| Qwen3.6-35B (local) | 3 | **12.0** (10, 8, 18) | 288 K | 183 | 0.98 |
| Qwen3-Coder-Next 80B (local) | 3 | **24.7** (44, 17, 13) | 595 K | 205 | 0.95 |

Against the cloud arms at default effort the whole board orders as: **Opus 4.8 9.3 < Opus 4.7 10.3 <
35B 12.0 < Fable 5 13.0 < 80B 24.7 < Opus 5 31.0.** Two readings:

- **A 35B open-weights model on a laptop takes the same ~12 turns as the cloud frontier.** The
  "three generations flat at ~10 turns" cluster is not a Claude phenomenon; it spans vendors and a 20×
  size difference.
- **versions-blog's inference holds.** It claimed the 80B "mirrors Opus 5's profile" from tokens and
  seconds alone, before turns were recorded. On the turn axis: 24.7 vs 31.0 — close, and both far above
  everything else. The inference was sound.

Note the 80B's **variance is large** (44, 17, 13 — a 3.4× spread), much larger than the 35B's or any
cloud arm's. n=3 is thin for a stack that noisy, and a single 80B run is close to meaningless.

**Two harness faults surfaced in the local half, both caught by guards rather than published:**

1. **The 30-turn cap** (fixed before this half ran — see the commit). One of the three 80B runs took
   **44 turns**, so the old cap would have truncated it *on the routine task*. This is direct evidence
   that the cap was binding on real work, not merely arithmetically possible.
2. **oMLX 0.5.0rc1's memory enforcer refused to load the 80B.** Its `balanced` tier ceiling (~42.7 GB)
   is *below the model's own size* (43.85 GB), and the projection including a 262144-token KV cache is
   ~51.6 GB. All three m80 cells wrote nothing and failed in 8–10 s; the **no-write guard aborted the
   run** rather than recording false zeros, and the instant-failure-for-$0 signature matched the
   documented tell exactly. Fixed with an explicit `--memory-guard-gb 54` (under the kernel's ~56 GB
   Metal wired cap). **exp-38/39 ran this same model under plain `balanced`, which cannot have passed
   this enforcer — so it arrived or tightened in 0.5.0rc1, making the serving-layer *version* an
   uncontrolled stack variable in a project premised on the stack mattering.**

*Caveats:* one run (fast-mode rep3) persisted partial telemetry, so the **fast-mode control is n=2**.
All results are one language (Python) on the routine task — thinking level may well earn its cost on
harder work, which this experiment does not test. That is the obvious follow-up. The local arms carry
no `effort` factor (it is a Claude CLI flag with no Hermes equivalent), so they sit at their own
defaults and are comparable to the cloud arms' `default` column only.

### exp-48 — Fable 5 fills its gaps, and Opus 5's headline does not survive it

exp-46 crowned Opus 5 "the only model that clears the hard task in every language." That comparison was
**not like-for-like**: Fable 5 had only ever run 4 of the 13 languages (clojure/go/python/rust) on each
task, so its silence on the other 9 was mistaken for absence of capability. This experiment filled the
gap — `Fable 5 × the 9 missing languages × {bookshop, brazil-bench}` = 18 cells, n=1, prompt=neutral,
spec-gate ON, with the **120-minute wall** exp-46 learned it needed.

**Result: 18/18. Fable 5 cleared every gap language on BOTH tasks.** On the hard task it now stands at
**13/13 — exactly matching Opus 5's coverage.**

| brazil-bench, all 13 languages | n | pass | mean cost | mean time |
|---|---:|---:|---:|---:|
| **Claude Fable 5** | 21 | **1.00** | **\$10.47** | **18.2 min** |
| Claude Opus 5 | 13 | 1.00 | \$21.67 | 43.8 min |
| Claude Sonnet 5 | 15 | 0.93 | \$7.64 | 20.9 min |
| Claude Opus 4.8 | 42 | 0.57 | \$3.16 | 9.9 min |

Restricted to the **same 9 gap languages**, so the mixes are identical: Fable 5 \$12.47 / 19.3 min /
61.9 turns against Opus 5 \$25.70 / 52 min — **2.1× cheaper and 2.7× faster for an identical 1.00.**

**Languages only Opus 5 clears: NONE.**

**What this overturns.** exp-46's recommendation was "Opus 5 where nothing cheaper is proven," resting
on breadth no other model had. That justification is gone: Fable 5 is proven everywhere Opus 5 is, at
half the price and less than half the wall-clock. Opus 5's remaining distinction on this evidence is
that it is the most expensive way to obtain a result Fable 5 also obtains. **The hard-task routing
table, which selected Opus 5 for c/clojure/cpp/elixir/erlang, now selects Fable 5.**

**Method note — the failure mode this experiment was designed against.** The original comparison was not
wrong because a number was miscomputed; it was wrong because **an unrun cell reads exactly like a cell
that can't be run.** Fable 5's 4-language footprint made Opus 5 look uniquely broad, when the truth was
that nobody had asked Fable 5 the question. That is a systematic hazard for a project that adds models
incrementally, and the mitigation is the one applied here: when a headline claims uniqueness, fill the
comparison set before publishing it rather than after. The per-language matrix in optimal-blog exists
for this reason — an all-language average silently compares different language mixes.

*(Caveats kept honest: n=1 per cell, so these are coverage results, not reliability estimates — a 1.00
at n=1 is much weaker than Opus 4.8's 0.57 at n=42, and exp-47 is this repo's worked example of an n=3
result that did not survive n=5. What exp-48 establishes is that **Fable 5 can do these languages**, not
that it does them every time.)*

### exp-47 — gpt-oss-20b (OpenAI open weights): fast, uneven, not a replacement

First run of the **gpt-oss-20b** candidate (MXFP4 4-bit, ~12 GB) after its gate-probe passed —
**oMLX parses its Harmony tool calls into proper OpenAI `tool_calls`**, so unlike Laguna (arch wall)
and Devstral (unparseable Mistral format) it is fully servable AND drivable by Hermes. A lineage
probe: is a non-Qwen local model competitive? `language{python, go, typescript} × n=3` on bookshop,
ctx 131072 @ threshold 0.9, sampling matched to the 35B/80B baselines.

**Result (post-`recover`, extended to n=5) — compared with the local incumbents at their featured
config (80B = exp-38, ctx 0.9):**

| language | gpt-oss-20b (12 GB), n=5 | Qwen 80B (42 GB, n=3) | Qwen 35B (n=3) |
|---|---|---|---|
| **go** | **0.80** (4/5) — mean **102 s** | 1.00 — 345 s | 1.00 — 259 s |
| **typescript** | 0.60 (3/5) — 147 s | 1.00 — 1026 s | **0.00** (fails) |
| **python** | **0.40** (2/5) — 245 s | 1.00 — 440 s | 1.00 — 126 s |

**Headline: genuinely fast, but not reliable anywhere — it does not displace the 80B.** It is **3–7×
quicker** than the flagship from a quarter the memory, and it **beats the 35B on TypeScript** (0.60 vs
0.00), a language the 35B cannot do at all. But it is **perfect at nothing**, and Python at 0.40 is
disqualifying for a default. The right description is *fast and uneven*, not *fast and Go-solid*.

**Method note — replicates killed the headline twice.** This experiment is the clearest case yet for
n≥5:

| language | after n=1 | after n=3 | **final, n=5** |
|---|---|---|---|
| go | 1.00 | 1.00 | **0.80** |
| typescript | 1.00 | 0.67 | **0.60** |
| python | 1.00 | 0.33 | **0.40** |

The first replicate swept **3/3 at req-coverage 1.0** — "a 20B matches the 80B." n=3 demolished that
for python and typescript. And **n=5 then demolished the surviving claim**: Go held 1.00 through three
replicates and was about to be published as "matches the flagship at 3.6× the speed," which is exactly
the sentence the fourth and fifth replicates falsified. A single extra replicate was the difference
between a headline capability claim and a 0.80.

**The three all-zero failures are GENUINE — verified by reproduction, not assumed.** All-zeros on local
runs is this project's signature false-failure (four published conclusions have been harness artifacts),
so `rescore` was run first — it recovered 2 of 5 failures, and the remaining 3 were then reproduced by
hand rather than trusted:
- **typescript rep3** — `tsc` errors: duplicate identifier `db`, and `db` never exported from `./db`.
- **typescript rep5** — the model appended a *second copy* of the app into `index.ts`: two
  `export default app`, plus a call to an undefined `initDb`. Its agent log ends
  `⚠️ No reply: the model returned empty content after retries`.
- **python rep2** — the model wrote a local `httpx/` package to shim `AsyncClient(app=...)`. The shim
  imports *itself* (its `sys.path` juggling cannot work — it is already in `sys.modules`), so
  collection dies with `module 'httpx' has no attribute 'AsyncClient'`. A self-inflicted import cycle.

All three left real source trees and `"succeeded": true` metadata, which is precisely why they needed
checking; the zeros are the model's, not the harness's.

**Verdict:** keep the 80B as the featured local stack. gpt-oss-20b's value is **speed and lineage
evidence** (the OpenAI open-weights family is servable and drivable locally via Harmony tool-call
parsing) rather than any language it can be trusted with. The n≥5 follow-up that was queued here has now
run — this *is* it — and it removed the Go claim rather than confirming it.

### exp-46 — Claude Opus 5: 26/26 across every language and both tasks — at 3–7x the price

Added the new frontier model across **every supported language on both tasks** (n=1):
`language{python, go, typescript, rust, clojure, java, csharp, elixir, erlang, c, cpp, objc, swift}
× {bookshop, brazil-bench}` = 26 cells, prompt=neutral, spec-gate ON. **Model id verified three ways
before spending** — a bogus id 404s (so the CLI validates), `claude-opus-5` self-reports its id and
bills, and the live agent argv carried `--model claude-opus-5` while `provenance.json` recorded it.

**bookshop (routine): 13/13 — a clean sweep**, including java, where Opus 4.8 manages only 0.83.

**brazil-bench (hard). 13/13 at req-coverage 1.0** — and after the harness fixes below, no regressions:

> ### ⚠️ CORRECTION 3 — the "first/only model to clear the hard task everywhere" headline is WITHDRAWN.
>
> This entry originally read *"Opus 5 is the first model to clear the hard task in every language
> tried"*, and the recommendation "Opus 5 only where nothing cheaper is proven" was built on it.
> **[exp-48](#exp-48--fable-5-fills-its-gaps-and-opus-5s-headline-does-not-survive-it) falsified it.**
> Fable 5 had simply never been *run* on 9 of the 13 languages; when it was, it cleared **all 9**,
> reaching **13/13 on brazil at \$10.47 / 18.2 min against Opus 5's \$21.67 / 43.8 min.** Languages
> only Opus 5 clears: **none**.
>
> The error was not arithmetic — it was treating an **unrun cell as an unpassable one**. Opus 5's
> uniqueness was an artifact of who had been asked. Everything below about Opus 5's *own* results
> stands (26/26 is real); what does not stand is the claim that the coverage was exclusive, or the
> price premium that claim justified.

| brazil language | Opus 4.8 | **Opus 5** | |
|---|---|---|---|
| **rust** | 0.33 | **1.0** | ← beats 4.8 |
| **java** | 0.33 | **1.0** | ← beats 4.8 |
| **clojure** | 0.45 | **1.0** | ← beats 4.8 |
| go, typescript | 1.00 | 1.0 | matches |
| csharp, elixir, erlang, c, cpp, objc | *never run* | **1.0** | new ground |
| **python** | 1.00 | **1.0** *(was a harness false-failure — see Correction 2)* | matches |

**⚠️ CORRECTION 2 — brazil/python was a HARNESS false-failure, not a regression.** Digging into the
one apparent Opus 5 loss found the opposite of a model problem: the agent produced a complete MCP
server and **all 239 of its tests pass**. The scorer reported `test_coverage=0` because the project's
`pyproject.toml` sets `addopts = "-q"`, which combines with the scorer's own `-q` to make pytest
**doubly quiet** — it prints progress dots and *no* `N passed` summary line, so the pass-rate parser
found nothing and the mechanical gate failed a green suite. (`retort diagnose` compounded this by
labelling it GENUINE: it re-runs against the *archived* tree, where the same parse fails.) **Fix:** the
plain-test fallback now uses the **exit code** as the universal signal — the same principle already
applied to the C/C++/ObjC and Swift paths — since pytest exits 5 on "no tests collected", so rc==0
genuinely means tests ran and passed. Rescored: **python → test_coverage 1.00, brazil is 12/12**.
This bug would silently zero ANY Python project that configures quiet pytest output.

**⚠️ CORRECTION (added after comparing against Fable 5).** The first version of this entry called
Opus 5 "the first model to clear the hard task broadly." That over-claimed. **On the 4 brazil languages
all three models have actually run (clojure/go/python/rust), Fable 5 beats Opus 5 on every axis:**

| brazil, like-for-like (4 langs) | n | pass | \$/run | min/run | **\$/solved** |
|---|---|---|---|---|---|
| **Fable 5** | 12 | **1.00** | 8.98 | 17.3 | **8.98** |
| Opus 4.8 | 31 | 0.61 | **3.21** | **10.0** | 5.24 |
| Opus 5 | 4 | 0.75 | 13.59 | 25.5 | 18.12 |

Fable 5 is 4/4 where Opus 5 is 3/4, at **half the cost per solved task and 1.5× faster** — and it passes
brazil/python, which Opus 5 genuinely fails. On the ROUTINE task the gap is wider still: Fable 5 1.00 at
**\$1.05 / 2.4 min** vs Opus 5's **\$3.15 / 10.1 min**. **Opus 5's real claim is BREADTH, not
superiority:** it is the only model with brazil data for csharp, elixir, erlang, c, cpp and objc (six
languages, all 1.00) — but those are *untested* for Fable 5 and 4.8, not beaten. **Recommendation:
Fable 5 for routine and hard work in the languages it covers; 4.8 when cost dominates; Opus 5 only where
nothing else has been proven.** Obvious follow-up: **run Fable 5 on the other 9 brazil languages** to
make the comparison fair.

**Interpretation — a trade, not domination.** The hard task has been the standing ceiling: best local
0/6, and 4.8 reliable in only 3 of the 6 languages it had run. Opus 5 clears **eleven**, including all
three 4.8-blockers and six languages no model had ever attempted on brazil. But it **genuinely fails
brazil/python**, which 4.8 passes — diagnosed GENUINE ("tests do not run / do not pass on the archived
code"), not a tooling artifact. A single averaged score would have hidden both halves of that.

**The cost/time bill is real, and it is the other half of the result.** On the routine task Opus 5 is
**2.5–6× more expensive and 3–5× slower than 4.8 for the identical 1.00 outcome** (cpp \$6.72 vs \$1.08;
c \$5.43 vs \$1.28; python \$1.84 vs \$0.50). bookshop cost ~\$40 / 2.2 h wall; brazil ~\$234 / 8.8 h wall
(mean 47 min/cell). **So: keep 4.8 (or cheaper) for routine work — Opus 5 buys nothing there but a
bigger bill. Reach for Opus 5 when the task is hard**, which is exactly where it converts failures into
passes.

**Two config artifacts caught before they became false findings** (the recurring lesson):
1. **erlang and c "crashed"** — both were `Timeout after 3603s`, i.e. the **60-min hard wall**, not
   failure. Opus 5 is 3–5× slower, and brazil cells average 47 min. Raised the wall to **120 min** and
   both then **passed at 1.0** (erlang needed 53 min, c 53 min). Publishing the raw run would have
   claimed two capability failures that don't exist. (The exp-26 lesson — *the wall was masking
   capability* — recurring one tier up.)
2. **A "usage limit until 3pm" that wasn't.** The run exhausted quota at ~02:00 and the driver parked
   until the 15:00 daily reset — but a probe at 02:50 showed the quota already back (it was a short
   rolling window). Retry cadence changed to every 20 min, recovering **~12 idle hours**.

Also fixed here: `stall_minutes` was missing from the brazil workspace (a wedged cell would have burned
the full wall ×12), and bookshop's clojure "failure" was a scorer TOOLING false-zero that rescored to
1.00/0.97 — which is why bookshop is 13/13, not 12/13.

**FINAL (all 26 cells, post-recover/reevaluate): bookshop 13/13, brazil 13/13 — a perfect sweep.**
Cost/speed per solved cell: bookshop \$2.91 / 10.1 min, brazil \$20.00 / 43.8 min.

---

## Historical: harness bugs & the local re-baseline saga

Three harness bugs each moved a result more than the model choice did — all **unrecorded stack
variables**. The pattern, not the individual bugs, is the finding: *suspect the harness before the
model* (now enshrined in CLAUDE.md and `retort diagnose`).

| Bug | What it did | Fixed |
|---|---|---|
| **Playpen under `/var`** | Hermes refuses to write to a "sensitive system path", so the agent couldn't create files in its own workspace. A resilient model routed around it (burning turns); a weaker one wrote nothing → **false zero**. Hit 41/48 runs in exp-27, 6/6 in exp-26. | playpens → `~/.retort/work`; `retort diagnose` returns a **HARNESS** verdict; a no-write streak aborts the run. |
| **Sampling at `temperature: 1.0`** | oMLX's default, never recorded — cost roughly **half** the reliability of every local result. `repetition_penalty > 1.0` also derails the agent loop, even at the model card's value. | exp-27 measured it; correct sampling is the default and lives in optimal-blog's forbidden settings. |
| **Context silently 128K, not 256K** | The stack-reload hook rebuilt Hermes' per-model config map on a model switch, destroying `context_length: 262144` → Hermes fell back to 128K, while the config *and* provenance still read 262144. | Never rebuild the map; `context_length` is part of the preset + the reload signature; provenance now reports the **effective** per-model value. |

**Consequence:** every Hermes-based local result **exp-17 → exp-27** is an understated *floor*, not
a measurement — the re-baseline (exp-28 onward, correct sampling + true 256K + fixed playpen)
supersedes them. The most load-bearing conclusion overturned was the **"niche-language wall"**:
"never produced buildable code" was partly the write-refusal signature — though exp-38 later
confirmed clojure/csharp/elixir *are* genuine 0.00 even on the fixed 80B stack. Instrumentation
added to catch this class of bug: per-run **peak context** (`_max_context_tokens`, local + cloud),
and a `provenance.json` recording the **effective** sampling / context / revision hash / harness
settings.

---

## Rejected / parked model candidates

Candidates examined and removed from the queue (fit budget: ~56 GB wired GPU → ~45 GB weight
ceiling).

- **Ornith-1.0-35B — SKIPPED (vision-optimized VLM, agent-hostile sampling).** Downloaded,
  inspected, deleted (2026-07-19). Three disqualifiers at pre-flight: (1) the MLX build is a
  **multimodal VLM** (`Qwen3_5MoeForConditionalGeneration` + `vision_config`, served via
  `mlx_vlm`) — vision + Terminal-Bench focus, not our text CRUD/MCP niche; (2) its recommended
  sampling collides with three forbidden settings (temp 1.0, repeat_penalty 1.05, min_p — stripped
  by oMLX); (3) the linked 5-bit build is deprecated (points to `-5bit-XL`). **Lesson: check
  `architectures`/`model_type` in the HF `config.json` at intake — a "tuned Qwen" can be a VLM.**
- **Agents-A1 — DEPRIORITIZED (also VLM).** Verified 2026-07-19: identical
  `Qwen3_5MoeForConditionalGeneration` + `vision_config` — **the whole Qwen3.5-35B-A3B fine-tune
  family is VLM-arch**, not text-native like our production Qwen3.6-35B. Would need the `mlx_vlm`
  text path + a tool-parse gate-probe. Revisit only if we deliberately want to test the VLM serving
  path. (Was queued as the "agent-tuned beats general" head-to-head; that hypothesis is better
  tested by exp-41 self-repair or a non-VLM candidate.)
- **Poolside Laguna XS 2.1 (33B/3B MoE) — BLOCKED (arch not in mainline serving).** Gate-probe
  2026-07-21. Text arch (`LagunaForCausalLM`, 262K ctx), MLX + GGUF builds exist (~17 GB Q4), but it
  can't be served by anything mainline: **oMLX** lacks the `laguna` arch (mlx-lm 0.31.3) *and* the
  `poolside_v1` XML tool parser; **llama.cpp** (brew build 9910 *and* master) lacks the `laguna`
  arch too — its support PRs are **unmerged** (#25165 open, #25595 closed-unmerged) with open Metal
  MoE-overflow issues. Downloaded the Q4 GGUF and confirmed `llama-server` errors `unknown model
  architecture: 'laguna'`. Testable only via an experimental llama.cpp PR-branch build or vLLM (which
  has the `poolside_v1` parser). Deprioritised: modest expected value (30B-class) vs. building from
  an unmerged PR. Revisit once laguna lands in a mainline llama.cpp release. **Revisit path found (2026-07-22):** Ollama *does* ship `laguna-xs-2.1` (its bundled llama.cpp has the arch), and Poolside's own **`pool`** agent (ACP, speaks `poolside_v1` natively) drives it via `ollama launch pool --model laguna-xs.2`. So Laguna is testable by adding `pool` as a retort agent harness (bounded work, like the gemini/omp/opencode harnesses) pointed at Ollama-served laguna — no oMLX/llama.cpp arch gap on that path.
- **Devstral Small 2 (24B) — NOW UNBLOCKABLE via the llama.cpp backend.** oMLX doesn't parse its
  Mistral `[TOOL_CALLS]` format (exp-12/23 wall). But retort now has a **`serving.backend: llamacpp`**
  path (2026-07-21), and Devstral's Mistral arch + tool template *are* in mainline llama.cpp — so it
  can now be gate-probed via `llama-server --jinja`. Requeue if the agent-tuned-coder question is
  worth re-testing on a fair stack (its exp-23 0.17 ran at temp 1.0 through the write-refusal bug).
- **Excluded — too big for 64 GB:** gpt-oss-120b (~64–65 GB, over the wired limit), GLM-4.5-Air /
  4.7-Flash (borderline), and the multi-GPU tier (MiniMax M3 428B, GLM-4.6 355B, DeepSeek-V4-Pro,
  Kimi K2.6, Qwen3-Coder-480B).

## exp-60 — does "Terra clears every language" survive the correctness gate?  — DONE 2026-08-17

**Answer: no, but the gate found more harness bugs than model defects.** 11 cells, brazil ×
`gpt-5.6-terra` @ default × every language exp-56 covered, n=1, judge opus-4.8. Final:
**4/11 pass** (c, java, rust, typescript) — against exp-56's headline of "Terra clears every
remaining language". `requirement_coverage` is 1.00 on **five** of the seven failures, which is the
result the experiment existed to produce: the checklist credits a capability that exists in the code
and cannot be reached.

| language | factual | reqcov | verdict |
|---|---:|---:|---|
| c, java, rust, typescript | 1.00 | 1.00 | pass |
| clojure, cpp, objc | 0.50 | 0.83–1.00 | **data defect** — Athletico Paranaense split across two rows |
| erlang, elixir, swift | 0.00 | 0.92–1.00 | **interface defect** — every tool declares an empty `inputSchema` |
| csharp | 0.00 | — | **harness**: transient NuGet outage, needs a re-run |

**Finding 1 — one club decides three of the failures.** clojure, cpp and objc each return 21 rows
with Athletico Paranaense split in two: 27 played / 48 pts under the accented spelling and 11 played
/ 16 pts under the unaccented one. Total matches is exactly 760 (20 clubs × 38) in every case, so
fixture deduplication is *correct* — only club-name reconciliation fails, and only for this one pair.
The same 27/11 split appeared in luna/python back in exp-57, so it is now **four implementations
across two models and four languages**. It is the hardest normalisation case in the corpus and it is
what separates a pass from a fail.

**Finding 2 — three servers are unaskable.** erlang, elixir and swift each declare
`inputSchema: {"type": "object"}` with no properties, from a single shared one-line
`tool(name, description)` helper. The logic underneath is right — erlang scores
`requirement_coverage` 1.00 and answers `head_to_head` in 8.9 ms — but no client is ever told that
`season` is a parameter, so no client can ask for 2019. This is the cleanest instance the project has
produced of *capability present, capability unreachable*. It is also what motivated the two new
response columns (`mcp_conformance`, `mcp_client_facts`).

**Finding 3 — the harness produced three false failures out of eleven cells.** All three were
separable from real defects in minutes rather than re-runs, because `_factual.json` now stores the
server's own answer beside the verdict:

- **rust** scored 0.00 mid-run on a *correct* table: nested `record` object unread, plus the probe's
  competition list lacked the accented `Brasileirão` so it fell back to season-only and got Série A
  and Série B merged. Fixed, rescored to 1.00 (`eff9f0c3`). The run was stopped and restarted for it.
- **c** scored 0.50 on a *correct* table returned as one line of prose; `splitlines()` gave one row,
  so no per-row check could count more than one Atlético. Fixed, rescored to 1.00.
- **swift** scored 0.00 on everything with "swift build failed". Its code compiles clean in 2.91 s —
  the second-chance playpen had been seeded with attempt 1's `.build`, whose ModuleCache hard-codes
  attempt 1's path. `_seed_repair_workspace` was `copytree`-ing every directory from the prior
  attempt with no filter, so **every** self-repair inherited stale build output. Fixed; swift now
  scores `test_coverage` 1.00 and fails only on facts (the same empty-schema defect as erlang).

**Comparability.** Runtime figures are post-hoc, measured serially on a quiet machine during the
final rescore, not inline — `retort rescore` had been re-measuring timing with 4 workers, which swung
one rust cold start from 264 ms to 152 ms; it is now forced to 1 worker whenever runtime is in scope.
csharp and swift should be re-run before their cells are read as capability results.

## exp-61 — does Hermes 0.20.5 change anything?  — DONE 2026-08-22, null result

**No.** Same requirement coverage, same maintainability, duration distributions that overlap almost
exactly. The 0.18.2 numbers keep their shelf life and nothing in the blogs needs an asterisk.

Every local number in the corpus (360 runs, exp-17..exp-50) was produced by Hermes v0.18.2. Upstream
moved to v0.20.5 — 24,167 commits, 161 files and +64,258 lines in the agent core alone, a **new**
`agent/verify/` subsystem, and a rewritten turn loop (`run_agent.py` +3,663, `turn_context.py` +990,
`turn_summary.py` new). The hypothesis was that a rewrite that large moves turn count and duration
before it moves coverage. It moves neither.

Only the 0.20.5 arm ran; the 0.18.2 rows are exp-49's, as designed. Agent level `hermes-0205`.

| stack | version | n | mean | **range** | turns | tokens |
| --- | --- | --- | --- | --- | --- | --- |
| m35 | 0.18.2 | 3 | 183 s | **99–343 s** | 12.0 | 288 K |
| m35 | 0.20.5 | 3 | 203 s | **101–356 s** | 15.7 | 553 K |
| m80 | 0.18.2 | 3 | 205 s | **137–284 s** | 24.7 | 595 K |
| m80 | 0.20.5 | 3 | 224 s | **137–300 s** | 16.7 | 491 K |

`requirement_coverage` is **1.00 on all six runs**, matching baseline exactly. Maintainability 1.00
(m35) and 0.98 (m80), also matching.

**Why this is a null and not a slowdown.** The ranges overlap nearly completely — both m80 minima are
*identically* 137 s — and turns and tokens move in **opposite directions** across the two stacks
(m35 up, m80 down). A real effect does not reverse sign between two stacks running the same task.
The within-cell spread is the story: m35 ran 101 s / 179 K, then 356 s / 1,158 K, on identical
configuration. At n=3 against that dispersion, a ~10 % mean difference is unreadable.

**Read the single replicates as a cautionary tale.** The first m80 replicate came in at 13 turns
against a 24.7 baseline and 388 K tokens against 595 K — a spectacular-looking result that was
called out as such, and that regressed to the mean the moment replicates 2 and 3 landed. Same for
m35's first replicate at "17 % faster". Neither survived.

### What the experiment was actually worth: three harness bugs

**1. Hermes ≥ 0.20 ignores the spawn cwd** and operates in `$HOME`. The first smoke run scored 0.00
on everything with no files written; the agent explained it itself — *"The current working directory
is /Users/… (your home directory), and there is no TASK.md file here."* Measured, same dir + prompt +
model, only the binary differing: 0.18.2 → `/private/tmp/cwdtest`, 0.20.5 → `$HOME`. Neither
`--in DIR` nor `--no-restore-cwd` fixes it on the `-z` oneshot path; both were tested. `TERMINAL_CWD`
does, and `_build_env` now pins it to the playpen. `_assert_inside_playpen_root` could never have
caught this: the spawn cwd is correct and the agent relocates itself afterwards.

**2. Provenance measured the wrong binary.** `_tool_versions` ran a bare `hermes --version` off PATH
while every local experiment pins an absolute `serving.hermes_bin` precisely because hermes is
usually *not* on PATH (exp-43). With two versions installed, the recorded version could describe an
install that never ran — it would have mislabelled this very experiment. Now resolves the configured
binary and records `hermes_bin` beside the version. `LocalAgentConfig.bin` was also added so an
agent *version* can be a level of the agent factor at all; `serving.hermes_bin` is one value per
stacks file and cannot distinguish two profiles sharing a harness.

**3. The provisioned `venv` was being scored as agent-authored source — the serious one.**
`SKIP_PARTS` listed `.venv` but not `venv`, which is the name retort itself uses when it provisions
a venv into each python workspace (added 2026-07-30). Run-time scoring walked
`venv/lib/python3.x/site-packages`. Recorded vs a rescore of the *same* artifacts:

```
maintainability   0.27  ->  1.00
token_efficiency  1.00  ->  0.02
code_quality      0.83  ->  0.79
```

Wrong in both directions, and **the token_efficiency 1.00 is the dangerous one** — a perfect score on
every run reads as a flawless result, not a bug. It hid because `retort rescore` was always right:
the archived run dir has no venv, only the live playpen does, so recovery silently produced different
numbers than the run itself. exp-49/50 predate the venv change and are unaffected — their recorded
maintainability reproduces exactly on rescore. Post-07-30 experiments in master.db do not show the
signature (token_efficiency 0.01–0.1, not 1.00) but have not been rescored to confirm.

A fourth, smaller one: `--dry-run` rendered a naive replicate-major order while the runner actually
groups by stack, so the preview claimed six 42 GB stack reloads for a design that performs two. The
reload key is now computed once and shared by preview and runner.

### Comparability

exp-61 uses exp-49's settings verbatim — same stacks.yaml, `context_threshold` 0.9, per-model
featured sampling, `max_turns` 200 — with one variable, the Hermes binary. `agent.verify_on_stop`
stayed **off** in both arms: 0.20.5 ships a real self-verification subsystem, but enabling it is a
capability change rather than version drift, and mixing the two produces a delta nobody can
attribute. That is exp-62.

All six exp-61 rows in master.db carry the **rescored** metrics, not the run-time ones.

## exp-62 — does Hermes 0.20.5's verify-on-stop change local pass rates?  — NULL (unanswerable), 2026-09-01

**The factor works; the experiment could not measure it.** Three cell configurations were burned, and
the two arms that completed both sat at ceiling.

**What was delivered, and is solid:** `agent.verify_on_stop` demonstrably takes effect. Verified
inside the grid itself, not only in a smoke: the ON arm's transcripts carry
`finish_reason: verification_required` (2 and 1 occurrences) and all three OFF transcripts carry
zero. Retort also gained the ability to vary an AGENT setting as a factor at all — presets now take a
`hermes:` override block that deep-merges into the config and participates in the reload signature.

**Final grid (typescript x m35, n=3/arm):**

| arm | rep 1 | rep 2 | rep 3 |
|---|---|---|---|
| verify OFF | **1.00** (365 s) | failed — dependency | failed — dependency |
| verify ON | **1.00** (437 s) | **1.00** (1303 s) | killed by the stall guard at 3376 s |

One usable OFF point against two usable ON points, **all three at `requirement_coverage` 1.00**. The
hypothesis is that verify-on-stop converts NEAR-MISSES; with no near-miss in the completed cells there
is nothing for it to convert, so the null is structural rather than informative. This was
pre-registered before the cells landed, not rationalised after.

**Three cells burned, three distinct environmental causes** — the real finding:

1. **rust x m80** — the 42 GB model at full context sits on this machine's memory ceiling. The server
   aborted (`process memory limit exceeded, 51.9 GB against a 54.0 GB ceiling`) and died.
2. **rust x m35** — no memory crash, but sustained `adaptive_prefill_throttle` ground generation to
   ~1.2 KB/min; one cell burned the whole 90-minute wall. 60 min was a hard kill and 90 min was a hard
   kill, so raising the clock was not the fix.
3. **typescript x m35** — two OFF replicates lost because the model pinned `better-sqlite3@^9.4.3`,
   which ships no native binding for Node 26 / ABI 147, so its own tests cannot run. The cell that
   passed pinned ^11.6.0. Attributable to the deliverable, not the harness — and invisible to
   `requirement_coverage`, which sees the capability as implemented.

**Harness defects found and fixed along the way** (each has a regression test):

- `ensure()` trusted `_loaded_sig` without probing the port, so a server that died mid-experiment was
  never noticed and every later cell scored 0.00 against a dead port. This was also the
  previously-unexplained cause of exp-60's arm B failure.
- `_seed_repair_workspace` copied the prior attempt's build tree, so a second chance inherited a
  path-pinned `.build` and could never compile.
- `_store_run_result` labelled every conformance failure "tests did not run", including spec and
  factual ones.
- A `hermes:` override written flat lands a top-level key Hermes never reads — a silent no-op that
  would have run both arms verify-OFF.

**The stall guard works.** Cell 6 was killed with `stalled (no progress)` after the model pinned ~50%
CPU for 25+ minutes without emitting a token. Earlier in this experiment the guard was suspected of
being broken; it was not, and this is the positive confirmation.

**Where this factor should go next.** It needs a cell with genuine headroom AND an environment that
does not fail first. Every local option has now failed environmentally, in three different ways. The
next attempt should be a CLOUD arm, where none of memory pressure, prefill throttling, or local
native-build variance applies.

## exp-63 — does Graphify pay off on a LARGE repo?  — NULL, 2026-09-01

**The last open arm of the Graphify question, and it closes it.** The small-repo arms (exp-44/45)
found no benefit, which could always be waved away as "the repo was too small to need a knowledge
graph". This ran the same factor against a large real codebase — porting `the-goodies` (pinned at
tag v0.2.2) to Go as a `repo-pr` task — which is the case where a code knowledge graph is *most*
expected to pay off. It does not.

**Design:** `tooling{none, graphify} x go x funkygibbon-port x n=3`, cloud `claude-opus-4-8`,
judge held at opus-4.8. 6 cells, **$39.998**, ~15 min/cell.

| arm | test_cov | maintainability | idiomatic | tokens | cost | wall |
|---|---|---|---|---|---|---|
| none | 0.62 / 0.60 / 0.60 → **0.607** | 0.67 / 0.57 / 0.69 → **0.643** | **0.780** | **6.19 M** | **$6.27** | **834 s** |
| graphify | 0.68 / 0.60 / 0.65 → **0.643** | 0.70 / 0.72 / 0.73 → **0.717** | **0.797** | **7.49 M** | **$7.07** | **901 s** |

**Pass-proportion is 3/3 = 1.00 in BOTH arms.** The primary response is saturated, so it cannot
discriminate at all; everything below is secondary metrics.

### The real finding is about the design, not about Graphify

**n=3 vs n=3 cannot produce a significant result at α=0.05, whatever the effect size.** There are
only C(6,3) = 20 ways to split six runs into two arms of three, so the smallest two-sided
permutation p-value obtainable is 2/20 = **0.10**. The α=0.05 threshold is unreachable *by
construction*.

This is not hypothetical here. `maintainability` achieved **perfect separation** — every `none` run
(0.57, 0.67, 0.69) scored below every `graphify` run (0.70, 0.72, 0.73), with no overlap — and still
returned p = 0.100, because that is the floor. The strongest possible evidence this design can
generate is indistinguishable from its own noise ceiling.

| metric | none | graphify | Δ | ranges overlap? | perm p |
|---|---|---|---|---|---|
| test_coverage | 0.607 | 0.643 | +6.0% | yes | 0.400 |
| **maintainability** | 0.643 | 0.717 | **+11.4%** | **NO** | **0.100** (floor) |
| idiomatic | 0.780 | 0.797 | +2.1% | yes | 0.900 |
| tokens | 6.19 M | 7.49 M | +21.1% | yes | 0.200 |
| cost | $6.27 | $7.07 | +12.8% | yes | 0.200 |
| wall | 834 s | 901 s | +8.0% | yes | 0.400 |

**Consequence for this project: n=3 per arm is for screening, not for claims.** Any future two-arm
comparison that intends to *assert* a difference needs n≥5 per arm — C(10,5) = 252 gives a floor of
2/252 = 0.008, which clears even a 6-metric Bonferroni threshold of 0.0083. Re-read past two-arm
n=3 results in that light: they can rule effects *in* as worth pursuing, never *out*, and never
establish one.

### What can be said about Graphify

Graphify costs **+21% tokens and +12.8% dollars** and buys no pass-proportion benefit, on the task
type most favourable to it. That direction matches exp-44/45 exactly, where graphify also cost more
tokens than none. The `maintainability` separation is the one signal worth remembering — it is the
only metric whose arms do not overlap — but at the p-floor it is a hypothesis for a properly powered
run, not a result. **§2 of the queue is closed on this basis:** no further Graphify arms are planned.

### Two harness defects this experiment exposed

1. **`test_coverage` scored a real 21-file Go port as 0.0** — and the first cell died that way before
   the bug was caught, costing $1.47. `go test ./...` ran at the *repo root*, which for a `repo-pr`
   task is the base repo (`the-goodies`, a Python/TypeScript codebase with no `go.mod` anywhere),
   not the agent's new `wombat-go/` subdirectory. A greenfield task puts `go.mod` at the workspace
   root so this had never bitten; a repo-pr task structurally cannot. In the results a perfect port
   and an empty one were **identical**, which is the exact confusion this harness exists to prevent.
   Fixed by `_go_module_root()`: root `go.mod` wins; else the single subdirectory module; if several,
   stay at the root rather than guess which is the deliverable; hidden dirs ignored so a `.git`
   worktree cannot be mistaken for the port. The remaining 5 cells would all have failed identically.
2. **`graph_usage_score` overloads 1.0** — it means both "not applicable" (the `none` arm) and "graph
   built and consulted" (the `graphify` arm). Both arms report 1.00 here, meaning different things.
   Never average this column across arms; it inflates the consultation rate toward 1.0. Not fixed
   mid-experiment on purpose, since changing a scorer while cells are running makes completed and
   remaining cells incomparable. The fix is to return `None` for not-applicable.

**Cost estimation note.** This run was projected at ~$1.47/cell from the first *failed* cell, which
died before doing any work — an invalid basis. Real cost was ~$6.50/cell, 4.4x the estimate. Price a
cloud experiment from a cell that ran to completion, never from one that aborted early.

## exp-64 — does quantization bit-width move coding reliability?  — YES, 2026-09-03

**The first positive result in the inference-lever sweep beyond sampling, and the mechanism is not
the one the question assumed.** §3 asked whether "the last mile" is lost to 4-bit quant error — i.e.
whether quantization degrades output *quality*. On the 30B it does something more basic than that: it
determines whether the agentic loop **terminates at all**.

**Design:** `quant{4-bit, 8-bit} x language{python, go} x rest-api-crud x n=5` = 20 local runs, $0.
`mlx-community/Qwen3-Coder-30B-A3B-Instruct` at both bit-widths — same base model, same conversion
pipeline, same publisher, identical `group_size: 64`, so **bit-width is the only thing that varies**.

| | 4-bit | 8-bit | Fisher exact (two-sided) |
|---|---|---|---|
| **pass-proportion** | **1/10 = 0.10** | **7/10 = 0.70** | **p = 0.0198** |
| **unproductive-loop stalls** | **8/10** | **1/10** | **p = 0.0055** |

Both clear a 2-metric Bonferroni threshold of 0.025, and **both languages agree independently**:
python 1/5 -> 3/5, go 0/5 -> 4/5.

### The finding: 4-bit doesn't produce worse code, it fails to stop

The failure MODE separates more sharply than the pass rate. The 4-bit arm was killed by the stall
guard — "no progress for 25m, unproductive loop" — in **eight of ten runs**. The 8-bit arm stalled
once. A pass/fail column alone would have shown "4-bit is worse" and hidden the interesting part:
quantization error at 4 bits appears to destabilise the multi-turn tool loop, so the model circles
instead of converging. **Qualified 2026-09-04: that is true of THIS build, not of 4-bit generally —
the 80B's 4-bit build stalls at 0.04 across 131 runs on the same cells. See the analysis note at the
end of this file.** That is a different claim from "quantized models write worse code", and it
predicts something useful — the damage should show up on *agentic* tasks long before it shows up on
single-turn benchmarks, which is exactly where published perplexity/quant comparisons look.

Corroborating detail from the same runs: 4-bit cells produced a complete `main.py` and confidently
declared the task finished. **Refined by exp-66** — across its 20 further 4-bit runs the model wrote
25 implementation files AND 17 test files while scoring `test_coverage = 0.00` every time, so the
failure is not "writes no tests" (an over-generalisation from a single cell here). It writes code,
writes tests, declares itself done, and never converges on a state where the tests run. The model is
not incapable of the code; it is unreliable about *finishing the job*.

### What this does NOT establish

- **The 30B is a proxy.** The last-mile gap that motivated §3 is on the 35B and 80B, and neither can
  be tested cleanly on this hardware: the 35B is an unsloth UD *dynamic* quant with no matching
  6/8-bit from the same pipeline (bit-width would confound with quant *scheme*), and an 8-bit 80B is
  ~85 GB, past both RAM and disk. This answers the question for the 30B only.
- **Passing is not doing it well.** Test coverage among the 8-bit passes ranges 0.06 to 0.94 (mean
  0.54). The defensible claim is that 8-bit *clears the gate* where 4-bit cannot, not that it does
  the task well. The mechanical gate only requires coverage > 0.
- **Sampling was the 35B's tuned config** — TESTED AND CLEARED by exp-66. The 30B has never been
  tuned on this stack, so exp-64 borrowed the 35B's numbers; both arms shared them, so the contrast
  was safe, but the 4-bit's absolute level was not. exp-66 re-ran the 4-bit under the Qwen card's
  own sampling (top_p 0.8 vs 0.95) for 20 further runs and got **0/10 in both arms** — tightening the
  nucleus moved failures toward stalls rather than passes. The gap is not an artifact of borrowed
  sampling. A full empirical sweep (the exp-27 treatment) is still open but now low priority.
- **The 8-bit runs under more memory pressure.** 30.41 GB resident against the 4-bit's 16 GB, with 16
  `adaptive_prefill_throttle` events observed and generation at ~30 tok/s vs ~50. It won anyway.

### Verification that the arms were genuinely different

This factor's specific false-null is oMLX silently serving the cached 4-bit for both arms, which
would have produced a confident null meaning nothing. Four independent checks:
`config.json` reports `bits: 4` vs `bits: 8` (identical `group_size: 64`); on-disk sizes 16 GB vs 30
GB; retort's own provenance line records `quant=4 size=16G` and `quant=8 size=30G` with different
revision hashes; and the server log states `Loaded model: ...-8bit (actual: 30.41GB)` with process
RSS moving 16.6 GB -> 30.8 GB at the arm switch.

### Process notes

- **A viability smoke test was missing and nearly cost the experiment.** The full grid was launched
  having verified the *quant parameter* but never that the 30B could complete this task at all. The
  first two cells failed, and the runner batches by stack (all ten 4-bit cells before loading the
  8-bit), so the run would have spent ~4 hours before revealing anything about the contrast. It was
  stopped and a 2-cell 8-bit smoke run instead — which passed both, established the test bed, and
  justified the full grid. Verify the *test bed*, not just the parameter.
- **Disk, not compute, was the binding constraint.** The volume hit 15 GB free of 926 GB and deleting
  ~110 GB of stale caches reclaimed almost nothing, because an APFS TimeMachine local snapshot pins
  freed blocks. `tmutil thinlocalsnapshots` plus pruning 57 GB of non-featured model weights restored
  205 GB. See the standing method notes.

## exp-65 — Fable 5.1: does the point release move TIME and COST?  — YES for effort, 2026-09-01

**The first properly powered two-arm comparison in this project, and it found something.** Fable 5.1
released 2026-09-01. Model id `claude-fable-5-1`, established from the CLI's own model catalog (which
lists `claude-fable-5`, `claude-fable-5-1`, `claude-fable-5-mythos-5`) and confirmed with a live call,
not guessed. Required Claude Code 2.1.250 -> 2.1.257: the older CLI rejects the id as "not described
by this version's model catalog".

**Why the response is time and cost, not pass-proportion.** Fable 5 scores **1.00 on every cell it has
ever run** — 13 languages x 2 tasks, 52 runs, no exceptions — *and* 1.00 at low effort. A reliability
comparison was therefore guaranteed to return 1.00 vs 1.00 and measure nothing, the same structural
null that made exp-62 unanswerable. Efficiency was wide open, so efficiency is what was measured.

**Design:** `effort{low, default} x language{python, go, rust, typescript} x prompt{neutral, none}`,
`rest-api-crud`, n=3 per cell. 8 cells, 24 runs, **$38.20**.

### Result: low effort is strictly cheaper at identical quality

| metric | low (n=12) | default (n=12) | ratio | exact paired p |
|---|---|---|---|---|
| wall | 109.6 s | 184.4 s | **1.68x** | **0.0015** |
| cost | $1.33 | $1.91 | **1.45x** | **0.0010** |
| tokens | 368 K | 615 K | **1.67x** | **0.0010** |
| test_coverage | 0.930 | 0.927 | 1.00 | 0.75 (null) |

11 of 12 matched pairs favour `low` on time, cost and tokens; coverage is flat. All three clear a
4-metric Bonferroni threshold of 0.0125 with room to spare. **Default effort buys nothing measurable
here and costs 68% more wall-clock and 45% more money.**

The test is an **exact paired permutation** over the 12 (language, replicate) pairs — 2^12 = 4096
sign-flips, enumerated, not sampled. Pairing is legitimate because the design crosses effort against
language, so every language contributes a matched low/default pair in each replicate. `prompt`
alternates by language (python/rust pair low-with-neutral, go/typescript pair low-with-none), so its
effect cancels when pooled across all four rather than riding on the effort contrast.

### The design decision that made this readable — and it was a deliberate deviation

A **quarter** factorial was requested. The generator's quarter fraction of the 16-cell design came out
fully aliased on the one contrast the experiment exists to measure:

    low      python      neutral
    low      go          none
    default  rust        neutral
    default  typescript  none

`low` runs only python/go and `default` only rust/typescript. rust and typescript are the slower,
costlier languages here, so **"default is slower and dearer" would have come out guaranteed** — as an
artifact of which languages landed in which arm. A quarter of 16 cannot cross a 2-level factor against
a 4-level one; 8 cells is the minimum that can. The design was therefore written by hand as a **half**
fraction crossing effort x language completely and balancing effort x prompt 2/2. `design.csv` must
not be regenerated — `retort design generate` would restore the confound.

**This is the counter-example to exp-63.** exp-63 ran n=3 per arm and could not reach significance even
with perfect separation, because its permutation floor was 0.10. Here the effort main effect pools to
n=12 per arm, the floor drops to ~2^-12, and a real effect came out at p=0.001. Same project, same
week: the difference is entirely in how the design was sized.

### Fable 5.1 vs Fable 5 — flagged, NOT claimed

On the one cell both models have run (`rest-api-crud` / python / neutral):

| | wall | cost | tokens |
|---|---|---|---|
| Fable 5 low (exp-49, n=3) | 49.0 s | $0.909 | 131 K |
| Fable 5.1 low (n=3) | 85.3 s | $1.144 | 286 K |
| Fable 5 default (n=3) | 107.0 s | $1.207 | 352 K |
| Fable 5.1 default (n=3) | 127.1 s | $1.447 | 500 K |

5.1 looks **more expensive than 5.0** — 1.74x the wall-clock and 2.19x the tokens at low effort. Three
reasons this is a flag and not a finding: it is n=3 vs n=3, below the threshold exp-63 established;
5.1's own spread on that cell is wide ([59.9, 108.5, 87.5] s); and the CLI moved 2.1.250 -> 2.1.257
between the two, so **agent version is confounded with model version**. That confound was accepted
deliberately for the effort question (where both arms share one CLI and it cancels); it does NOT
cancel in a cross-model comparison. Re-running 5.0 on the current CLI at n>=5 would settle it.

**Smoke test, recorded before launch:** `--effort` demonstrably reaches 5.1 — thinking tokens 1089 at
low vs 1310 at default, 21.0 s vs 25.1 s on a fixed reasoning prompt. Without that check, an effort
flag silently dropped by a new model would have made both arms identical and produced a confident null.

## exp-66 — does 30B-tuned sampling rescue 4-bit?  — NO, exp-64 hardens, 2026-09-03

**Purpose: attack exp-64's own result rather than build on it.** exp-64 found 8-bit beating 4-bit
0.70 vs 0.10, with the 4-bit arm killed by the stall guard in 8 of 10 runs. But exp-64 ran both arms
at the **35B's** tuned sampling, because the 30B has never been tuned on this stack. That could not
have confounded the quant *contrast* (both arms shared it) but it could absolutely have set the
4-bit's absolute level — and the threat was specific, not hypothetical: the 4-bit failure is a *loop*
pathology, and this project has already measured sampling causing exactly that (`repetition_penalty`
derailing the tool loop even at the model card's recommended value). exp-64 ran 4-bit at a permissive
`top_p: 0.95`.

**Design:** `sampling{s35, qwen-card} x language{python, go} x rest-api-crud x n=5` = 20 runs, $0,
**4-bit only**. Presets verified BY PARSING to differ in nothing but the sampling block.

| arm | temperature | top_p | passes | stalls | fails |
|---|---|---|---|---|---|
| `s35` (exp-64's config) | 0.6 | 0.95 | **0/10** | 6 | 4 |
| `qwen-card` | 0.7 | **0.8** | **0/10** | 9 | 1 |

**Result: no rescue.** Twenty further runs, zero passes. Tightening the nucleus moved failures
*toward* stalls (6 -> 9), which is the opposite of a rescue. exp-64's conclusion therefore hardens:
the 4-bit's inability to finish this task is a property of the quantization, not an artifact of
borrowing the 35B's sampling.

`repetition_penalty` was held at **1.0 in both arms**, deliberately not adopting the Qwen card's
1.05. That value is already known here to derail the tool loop; importing it would have confounded
the nucleus change with a known-harmful penalty, and stalls are the very thing being explained.

### Bonus: an independent replication of exp-64's 4-bit baseline

The `s35` arm is exp-64's 4-bit cell re-run in a **separately launched experiment**: 0/10 with 6
stalls here against 1/10 with 8 stalls there. The stall pathology reproduces across runs, which is
worth more than either experiment alone — it rules out the possibility that exp-64's 4-bit arm was
one unlucky session.

### What the failure actually is — correcting a loose claim

exp-64's write-up says a 4-bit cell "never wrote tests". That was true of that cell but is the wrong
generalisation. Across exp-66's 20 runs the 4-bit wrote **25 implementation files and 17 test files**
— roughly one test file per run in the `qwen-card` arm — and still scored `test_coverage = 0.00` in
**every single run**. The model is not failing to author tests. It is failing to reach a state where
they run: 15 of 20 runs were killed mid-flight by the stall guard, and the 5 that completed produced
tests that did not pass. The task's own requirement R12 is explicit — ">= 3 tests exist **and run**
(test_coverage > 0)" — and the self-repair second chance fired with that feedback and still failed.

So the accurate statement of the 4-bit's failure mode is **"cannot converge on a working, tested
deliverable"**, not "writes no tests" and not "writes bad code". It writes plausible code, writes
tests, declares itself finished, and cannot close the loop.

### Caveat this does NOT remove

`qwen-card` is the **model card's** recommended sampling, not an empirically tuned 30B config. A real
sampling sweep on the 30B (the exp-27 treatment) could still find a config that rescues 4-bit. What
exp-66 rules out is the cheap and most plausible version of that objection — that exp-64's result was
an artifact of using another model's numbers. A full sweep remains open, but is now much lower
priority: two independent configs, twenty runs, zero passes.

## exp-67 — 6-bit: where is the knee?  — TWO CURVES, not one, 2026-09-03

**The question assumed a single curve. There are two, and they have different shapes.** exp-64 gave
4-bit 0.10 vs 8-bit 0.70 and exp-66 ruled out sampling as the cause. exp-67 adds the middle rung and
finds that the *termination* failure and the *quality* failure are separate phenomena.

**Design:** the new level ONLY — `6-bit x language{python, go} x rest-api-crud x n=5` = 10 runs, $0,
compared against exp-64's existing 4-bit and 8-bit rows. Legitimate because the q6 preset was
verified BY PARSING to differ from exp-64's q8 in nothing but the model id (identical sampling,
context, threshold), and nothing in the scoring path changed between the two.

| bits | size | pass-proportion | stalls |
|---|---|---|---|
| 4 | 16 GB | 0.10 (1/10) | **8/10** |
| **6** | **23 GB** | **0.40 (4/10)** | **1/10** |
| 8 | 30 GB | 0.70 (7/10) | 1/10 |

### Curve 1 — the stall pathology is a THRESHOLD, and it sits below 6 bits

| comparison | stalls | Fisher exact |
|---|---|---|
| 4 vs 6 bit | 8/10 vs 1/10 | **p = 0.0055** |
| 6 vs 8 bit | 1/10 vs 1/10 | p = 1.00 |

The "cannot terminate" failure that dominated exp-64 — the agent circling in an unproductive tool
loop until the stall guard kills it — is **entirely cured by going from 4 to 6 bits**, and six bits
is as good as eight. This is the well-supported half of the result.

### Curve 2 — output quality keeps improving, linearly, past the threshold

Pass-proportion is 0.10 -> 0.40 -> 0.70: **exactly linear at +0.15 per bit**, with no knee. But the
statistics do not support reading the intermediate steps:

| comparison | pass | Fisher exact |
|---|---|---|
| 4 vs 6 bit | 1/10 vs 4/10 | p = 0.3034 |
| 6 vs 8 bit | 4/10 vs 7/10 | p = 0.3698 |
| 4 vs 8 bit | 1/10 vs 7/10 | **p = 0.0198** |

Only the extremes separate. At n=10 per level a 0.30 step is not resolvable — the linear trend is
**suggestive, not established**, and saying otherwise would repeat exp-63's mistake of reading a
tidy-looking pattern as a result. Establishing the 6->8 step needs n>=20 per level.

### What this means in practice

**Two different things break at 4 bits, and they are fixed at different prices.** 6-bit costs 7 GB
more than 4-bit and buys the *entire* termination fix — the model stops circling. 8-bit costs a
further 7 GB and buys more finished-and-correct deliverables, but that step is not statistically
established here. On a 64 GB machine where the 8-bit's 30 GB is tight alongside a 262144-token KV
cache (exp-64 logged 16 `adaptive_prefill_throttle` events on the 8-bit and none of that pressure on
smaller builds), **6-bit is the defensible recommendation** and 8-bit is the option if the memory is
spare.

### Why this matters beyond this model

The two curves have different implications for how quantization is normally evaluated. Published
quant comparisons measure perplexity or single-turn benchmark scores — which would capture Curve 2
(gradual quality loss) and would be **blind to Curve 1 entirely**, because a single-turn generation
cannot exhibit a failure-to-terminate pathology. The lever that mattered most here is invisible to
the standard measurement. That is the meta-prize §3 was set up to chase, and this is the first
concrete instance of it.

### Verification

Same false-null guard as exp-64, four independent checks: `config.json` reports `bits: 6` with
`group_size: 64` matching both other arms; on-disk size 23 GB sits between 16 GB and 30 GB; retort's
provenance records `quant=6 size=23G` with its own revision hash; and oMLX RSS measured 25.5 GB
during the run, between the 4-bit's 16.6 GB and the 8-bit's 30.8 GB.

## exp-68 — is the stall threshold about BITS or about ERROR?  — ERROR, decisively, 2026-09-03

**This reframes exp-64 and exp-67, and produces the most useful practical result of the quant
sequence.** exp-67 described the agentic stall pathology as "a threshold below 6 bits". But bits and
quantization *error* are confounded in a bit-width ladder — every rung both adds bits and reduces
error — so that phrasing assumed the answer. `-DWQ` (distilled quantization) breaks the confound: it
is **4 bits with materially lower error**, distilled against the full-precision model rather than
round-tripped. It holds bit-width at the level that stalls and moves only the error.

**Design:** the new level ONLY — `4bit-DWQ x language{python, go} x rest-api-crud x n=5` = 10 runs,
$0, against exp-64's and exp-67's existing rows. Preset verified by parsing to differ from exp-64's
plain 4-bit in nothing but the model id; `config.json` confirms `bits: 4, group_size: 64` (identical
to plain 4-bit) and oMLX RSS measured 16.7 GB against plain 4-bit's 16.6 GB — same bits, same size.

### The full matrix

| build | bits | size | pass | stalls |
|---|---|---|---|---|
| `4bit` | 4 | 16 GB | 0.10 (1/10) | **8/10** |
| **`4bit-DWQ`** | **4** | **16 GB** | **0.80 (8/10)** | **0/10** |
| `6bit` | 6 | 23 GB | 0.40 (4/10) | 1/10 |
| `8bit` | 8 | 30 GB | 0.70 (7/10) | 1/10 |

### The answer: error, not bits

Holding bit-width and footprint fixed and changing only quantization quality:

| | DWQ-4bit | plain 4-bit | Fisher exact (two-sided) |
|---|---|---|---|
| stalls | **0/10** | 8/10 | **p = 0.00071** |
| pass | **0.80** | 0.10 | **p = 0.0055** |

The termination pathology is **a function of quantization error, not of bit-count**. exp-67's "6-bit
threshold" was not about six bits: 6-bit was simply the first rung in that ladder whose error fell
below whatever level destabilises the multi-turn tool loop. DWQ reaches that level at four bits.

### The practical result: 8-bit reliability at 4-bit memory cost

| | DWQ-4bit (16 GB) | 8-bit (30 GB) | Fisher |
|---|---|---|---|
| pass | 8/10 | 7/10 | p = 1.00 |
| stalls | 0/10 | 1/10 | p = 1.00 |

**Statistically indistinguishable at 47% of the memory.** This matters concretely on a 64 GB machine:
exp-64 logged 16 `adaptive_prefill_throttle` events on the 8-bit, which sits at 30.41 GB against a
54 GB guard with a 262144-token KV cache on top. The DWQ build has none of that pressure. **The
recommendation for the 30B is now `4bit-DWQ`, not 6-bit** — which supersedes exp-67's advice, written
before this arm existed.

DWQ vs 6-bit is 8/10 vs 4/10 (p = 0.17) — directionally better and cheaper, but not established.

### What this says about how quantization is normally evaluated

exp-67 noted that published perplexity and single-turn benchmarks would be blind to the stall
pathology, because a single-turn generation cannot fail to terminate. exp-68 sharpens it: the
variable those benchmarks *do* track — quantization error — turns out to be the right one, but the
*failure it causes* in agentic use is one they structurally cannot observe. A quant scheme could look
marginally better on perplexity and be the difference between an agent that finishes and one that
circles for 25 minutes.

### Caveats

- **Pass counts include self-repair.** 5 of the 8 DWQ passes were first-try; 2 passed on the second
  chance after evaluation feedback, and 1 more was recovered by re-scoring. Reported together here
  because exp-64's and exp-67's numbers are counted the same way (from `status='completed'`), so the
  comparison is like-for-like — but a first-try pass is stronger evidence than a repaired one.
- **One model, one task, two languages.** Whether DWQ closes the gap on the 35B/80B, or on harder
  tasks, is untested.
- **`-dwq-v2` and the 6/8-bit DWQ builds exist** and were not tested. If DWQ-4bit already matches
  8-bit, higher-bit DWQ is unlikely to be the interesting direction; a DWQ 30B against the 80B is.

## exp-69 — does DWQ's stall-elimination generalize to harder languages?  — YES, 2026-09-04

**exp-68's effect holds where the model is genuinely out of its depth.** exp-68 measured DWQ's
stall-elimination on python and go, the two languages this 30B handles best. The obvious objection is
that it was an easy-cell artifact. exp-69 re-runs the same comparison on rust and typescript, where a
30B is well past its range.

**Design:** `quant{4bit, 4bit-DWQ} x language{rust, typescript} x rest-api-crud x n=5` = 20 runs, $0.
Both arms fresh — there was no plain-4bit rust/typescript baseline on this stack. Presets verified by
parsing to differ in nothing but the model id; identical 4 bits, identical 16 GB, RSS 16.6 GB both.

| arm | bits | size | **stalls** | pass |
|---|---|---|---|---|
| plain 4-bit | 4 | 16 GB | **9/10** | 0/10 |
| **4bit-DWQ** | 4 | 16 GB | **0/10** | 2/10 |

**Stalls: 9/10 vs 0/10, Fisher exact two-sided p = 0.00012.**

Pooling with exp-68's python/go arms — same comparison, four languages, 40 runs:
**DWQ 0/20 stalls vs plain 17/20, p = 2.6e-8.** Across every language tested, at identical bit-width
and footprint, distilled quantization eliminates the agentic termination pathology completely.

### The design decision that made this measurable

**Pass-proportion floored, exactly as predicted: 0/10 vs 2/10 (p = 0.47).** Had passes been the
response variable this would have been another unanswerable null — the failure mode exp-62 recorded
and the reason the harder *task* (`brazil-soccer-mcp`) was rejected in the plan: the 80B scores only
0.17 there and the 35B 0.25, so a 30B would have floored in both arms and measured nothing.

Choosing **stalls** as the primary response is what let a floored-pass experiment still answer its
question. Recorded as a method note: when a comparison is expected to floor on the headline metric,
look for a response variable that stays measurable at the floor.

### What the effect IS and is not

DWQ does not make a 30B competent at rust. Both its passes came via **self-repair** (second chance,
after evaluation feedback), and they are marginal — coverage 0.14 and 0.85 with maintainability 0.59
and 0.26. What DWQ changes is the failure MODE: it converts *"circles in an unproductive tool loop
until the 25-minute guard kills it"* into *"terminates, usually with a wrong answer"*.

That distinction is worth more than the pass column suggests. A model that finishes and fails costs
one cell and returns a diagnosable artifact; a model that circles burns the entire wall clock and
returns nothing. For anyone running an agent loop unattended, that is the difference between a usable
and an unusable stack — and it is invisible to pass-proportion alone.

### Standing conclusion for the 30B

`4bit-DWQ` is the build to use: 16 GB, no stall pathology across four languages, and pass-proportion
on python/go (0.80) statistically indistinguishable from the 8-bit at 30 GB. This supersedes exp-67's
6-bit recommendation, which was written before the DWQ arm existed.

## Analysis note — the stall pathology is NOT a property of "4-bit"  — 2026-09-04

**No new runs; this is 1,227 archived runs re-read after exp-68/69.** It corroborates the
error-not-bits conclusion from data those experiments did not use, and it corrects a loose phrasing
in exp-64's write-up.

Stall (`crashed`) rate by local build, whole archive:

| build | n | stalls | rate |
|---|---|---|---|
| **30B-4bit (plain)** | 40 | 32 | **0.80** |
| devstral | 12 | 7 | 0.58 |
| 35B (unsloth UD-4bit) | 178 | 24 | 0.13 |
| 30B-6bit | 10 | 1 | 0.10 |
| 30B-8bit | 12 | 1 | 0.08 |
| **80B-4bit** | 131 | 5 | **0.04** |
| **30B-4bit-DWQ** | 20 | 0 | **0.00** |

Matched on task and language, so this is not a task-mix artifact:

| both 4-bit, both Qwen3-Coder | python/go | rust/typescript |
|---|---|---|
| 30B-4bit | 23/30 stalled | 9/10 stalled |
| **80B-4bit** | **2/57 stalled** | **1/22 stalled** |

**This is the strongest available evidence for error-over-bits, and it is free.** If *bit-width* were
the cause, the 80B at 4 bits would stall as badly as the 30B at 4 bits. It does not — 0.04 against
0.80 on identical cells. Larger models quantize more gracefully (more parameter redundancy per unit
of information destroyed), so "4-bit" corresponds to a **lower effective error** in the 80B, placing
it below the threshold that destabilises the agentic loop. exp-68 demonstrated the same thing by
lowering error at fixed bits; this shows it from the opposite direction, by holding bits fixed and
changing the model.

**Correction to exp-64's phrasing.** That write-up says "quantization error at 4 bits destabilises
the multi-turn tool loop". Read as a claim about 4-bit builds in general, that is wrong — the 80B's
4-bit build is one of the most stable in the archive. The accurate statement is that **the 30B's
4-bit build sits above the error threshold**, and neither the bit count nor the format alone predicts
which builds do.

**Practical consequence.** Do not generalise "avoid 4-bit" from exp-64/68/69. The rule is
per-model: measure the stall rate. The archive now gives it for free on any build with runs, and it
is a far cheaper screen than a pass-proportion grid — 20 runs of a new build will show a 0.80-vs-0.00
difference immediately, where distinguishing pass rates needs many more.

**Why this closed a candidate rather than opening one.** It was run to decide whether a
scheme-vs-scheme experiment on the 80B (`mxfp4` vs `4bit`, the nearest feasible substitute for a
DWQ-on-80B test) was worth ~42 GB and ~7 hours. It is not: at a 0.04 stall rate the 80B has no
pathology for a scheme change to fix, and the only response left would be pass-proportion on rust,
which needs far more than n=5 to move. One SQL query replaced a day of compute.

## exp-72 — GPT-6 Astra at low effort vs the frontier set  — cost/time result, 2026-09-09

**The new Codex model (`gpt-6-astra`), measured at low effort on the routine task.** Every existing
low-effort row was already 1.00, so — like exp-65 — the response is **cost and time at held
reliability**, not pass rate. Astra confirmed 1.00 (`requirement_coverage`) on all four languages it
ran, so the interesting numbers are the resource ones.

**Design:** `gpt-6-astra × codex × effort=low × language{python, go, rust, typescript} ×
rest-api-crud × n=3`, judged by opus-4.8. Only Astra ran (incremental); the comparison set is the
archive. **Codex hit a usage/rate limit at cell 11 of 12**, so typescript is n=2, not n=3.

| language | Astra low | Fable 5.1 low | Opus 5 low | Terra low |
|---|---|---|---|---|
| python | 1.00 · **$0.60** · 107 s | 1.00 · $1.14 · 85 s | 1.00 · $0.75 · 117 s | 1.00 · $0.16 · 88 s |
| go | 1.00 · **$0.78** · 190 s | 1.00 · $1.28 · 108 s | 1.00 · $0.87 · 149 s | 1.00 · $0.22 · 135 s |
| rust | 1.00 · **$0.78** · 205 s | 1.00 · $1.38 · 121 s | — | — |
| typescript | 1.00 · **$1.01** · 238 s | 1.00 · $1.40 · 123 s | — | — |

### What it shows

**A $50/M-output list price does NOT produce Opus-class bills at low effort.** Pooled over the four
languages, Astra averages **$0.79/run against Fable 5.1's $1.30 — 1.64× cheaper** — and is cheaper
than Fable on every single language (python 1.9×, rust 1.8×, go 1.6×, typescript 1.4×). The mechanism
is the exp-55 one: codex stays terse (low output-token counts), so a high per-token price still lands
a cheap run. Astra is also slightly cheaper than Opus 5 on the two shared cells.

**But it is the slowest of the four, and not the cheapest.** Astra averages 185 s/run against Fable
5.1's 109 s — **1.69× slower**. And within OpenAI's own line it is ~**3.6× Terra's cost** ($0.79 vs
~$0.19); Terra passes the same routine cells at 1.00. So at low effort on routine work the cost
ranking is **Terra ≪ Astra < Opus 5 < Fable 5.1**, and Astra is last on speed.

### What it does NOT settle — and the honest limit

Every cell is at the reliability ceiling, so this measures cost and time only. Astra is OpenAI's
frontier *reasoning* tier; the case for it is the **hard task** (`brazil-soccer-mcp`), where routine
saturation lifts and frontier reasoning could actually separate — exactly what the queue entry
flagged. That comparison did not run: the codex rate limit stopped the routine grid at 11/12, and a
hard-task grid at $50/M output is a much larger codex spend. **The hard-task Astra run is the
follow-up**, gated on codex budget. n is 2–3 per cell; the cost/time gaps are consistent across all
four languages but not powered for significance.

### Harness finding: a transient false-zero in the python scorer

Two of three python cells (and the smoke's first attempt) recorded `test_coverage=0` on the first
scoring pass, then rescored cleanly to 0.93–0.99 with no code change. Cause: `install_project_deps`
in `scoring/scorers/_venv.py` runs `pip install -r requirements.txt` with `capture_output=True` and
**no returncode check**, catching only `TimeoutExpired`/`FileNotFoundError` — so a transient pip
failure leaves flask uninstalled and pytest fails collection, scoring a false 0. Its own docstring
warns of exactly this. Only the python path is affected (go/rust/typescript resolve deps through their
own toolchains). It is recoverable by a free `retort rescore`, but it is a live instance of the one
thing this project exists to prevent — a non-result recorded as a zero — and is fixed separately.

## exp-73 — GPT-6 Astra on the HARD task at low effort  — COMPLETE, 2026-09-11

**Astra clears the hard task at low effort in every cell, at roughly a third of Opus 5's cost and
six times Terra's.** Run over two days: 2 cells landed 2026-09-10 before codex rate-limited, the
remaining 4 on 2026-09-11 after the limit reset (`--resume` correctly skipped the completed pair).

**Design:** `gpt-6-astra × codex × effort=low × language{python, go} × n=3` on `brazil-soccer-mcp`,
using the same `github://brazil-bench` guide as exp-55 so the task is identical to the comparators.
**6/6 cells, $14.20 grid + $3.32 smoke = $17.52.** Judge opus-4.8.

| model (low effort, brazil) | python | go |
|---|---|---|
| **gpt-6-astra** (n=3) | **1.00 · $2.01 · 517 s** | **1.00 · $2.72 · 650 s** |
| claude-opus-5 (n=1) | 1.00 · $8.14 · 1121 s | 1.00 · $7.03 · 971 s |
| gpt-5.6-terra (n=1) | 1.00 · $0.38 · 262 s | 1.00 · $0.39 · 210 s |

Pooled: Astra **$2.37 / 584 s**, Opus 5 **$7.59 / 1046 s**, Terra **$0.39 / 236 s** — so Astra is
**~3.2× cheaper and ~1.8× faster than Opus 5**, and **~6.2× dearer and ~2.5× slower than Terra**.

### Why the comparison holds despite n=1 comparators

The comparators have one replicate each, so no significance test is available and none is claimed.
What *is* available is a range argument: Astra's own spread is wide (python $1.36–$3.21, a 2.4×
within-arm range; go $2.06–$3.43), yet **its most expensive cell of six is still 2.0× below Opus 5's
single observation, and its cheapest is 3.6× above Terra's.** The separation is much larger than
Astra's own variance, which is the strongest statement this comparison set supports. Replicating
Opus 5 and Terra at low effort would be needed to test it properly — and is cheap for Terra (~$0.39
a cell), expensive for Opus 5 (~$7.60).

### The finding that outlasts the run: brazil no longer discriminates

Every cell of every model here is **1.00**. `brazil-soccer-mcp` was built as the hard task and it
still floors local models (the 80B manages 0.17), but at the cheap end of the effort dial it no
longer separates *frontier cloud* models at all — Astra, Opus 5 and Terra are indistinguishable on
reliability and differ only in price and clock. **A task that separates today's frontier models must
be harder than brazil.** That is now the binding constraint on this project's cloud-model work and
deserves its own design effort; measuring more frontier models on brazil will keep returning 1.00.

### Consistency with the routine task

exp-72 found the same shape on `rest-api-crud`: Astra 1.64× cheaper than Fable 5.1, slower, and
~3.6× Terra. exp-73 reproduces it on a task with roughly 10× the token volume. The mechanism is the
one exp-55 identified — **codex stays terse**, so a $50/M output price still yields a cheap run. The
smoke cell is an independent third python observation (1.00, $3.32, 960 s); it sits at the top of the
grid's python range, which is consistent rather than contradictory.

### Operational note

Codex rate-limited on two consecutive days (exp-72 at 11/12, exp-73 at 2/6). Both runs were saved
and resumable because the runner orders cells **replicate-major** (python-rep1, go-rep1,
python-rep2, …), so a truncation leaves balanced pairs rather than one complete arm and one empty.
Size future codex grids to survive truncation.

## exp-74 — Opus 5.5 across the effort ladder  — COMPLETE, 2026-09-23

**36/36 runs completed, 0 failed, and `requirement_coverage` = 1.00 in every single one.** Opus 5.5
(`claude-opus-5-5`, released 2026-09-22) measured on `rest-api-crud` at all six effort levels in
python and go, n=3 per cell, prompt `neutral`, judge opus-4.8. Only 5.5 ran; Opus 5 is its existing
master.db baseline (incremental principle).

**This is an efficiency result, and the design said so in advance.** Every `claude-opus-5` row on
this task already scored 1.00 at every effort level, so a reliability contrast was a guaranteed
structural null — the same one that made exp-62 unanswerable. The pre-registered response was wall
time, cost and tokens. 5.5 scoring 1.00 in all 36 runs confirms the premise rather than adding to it.

### The ladder, matched against Opus 5

Exact two-sided permutation tests on the difference of means. `floor` is the smallest p this design
*can* report — with n=3 vs n=5 that is 1/C(8,3) = 0.018, so **the python low/medium/high results sit
exactly at the floor: as significant as the data can express, not marginally significant.**

**python**

| effort | n (5.5 v 5.0) | wall 5.5 | wall 5.0 | speedup | p | cost 5.5 | cost 5.0 | cheaper by | p | floor |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| low | 3v5 | **35 s** | 117 s | **3.33×** | 0.018 | **$0.381** | $0.750 | **1.97×** | 0.018 | 0.018 |
| medium | 3v5 | 84 s | 159 s | 1.89× | 0.036 | $0.590 | $0.929 | 1.58× | 0.018 | 0.018 |
| default | 3v3 | 83 s | 270 s | 3.27× | 0.100 | $0.587 | $1.381 | 2.35× | 0.100 | 0.100 |
| high | 3v5 | 132 s | 380 s | 2.88× | 0.018 | $0.788 | $1.736 | 2.20× | 0.018 | 0.018 |
| xhigh | 3v2 | 675 s | 716 s | 1.06× | 0.900 | $3.040 | $2.547 | **0.84×** | 0.200 | 0.100 |
| max | 3v5 | 2017 s | 1508 s | **0.75×** | 0.482 | $10.256 | $11.732 | 1.14× | 0.804 | 0.018 |

**go**

| effort | n (5.5 v 5.0) | wall 5.5 | wall 5.0 | speedup | cost 5.5 | cost 5.0 | cheaper by | p (both) | floor |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| low | 3v2 | 54 s | 149 s | 2.78× | $0.441 | $0.866 | 1.96× | 0.100 | 0.100 |
| medium | 3v2 | 135 s | 261 s | 1.93× | $0.707 | $1.253 | 1.77× | 0.100–0.200 | 0.100 |
| default | 3v0 | 91 s | — | — | $0.650 | — | — | — | — |
| high | 3v2 | 138 s | 449 s | 3.25× | $0.861 | $1.995 | 2.32× | 0.100 | 0.100 |
| xhigh | 3v2 | 371 s | 1101 s | 2.97× | $1.833 | $6.705 | 3.66× | 0.100 | 0.100 |
| max | 3v1 | 1534 s | 795 s | **0.52×** | $6.747 | $4.206 | **0.62×** | 0.500 | 0.250 |

Go's baseline is n=1–2, so every go contrast sits at its own floor and is **directional
corroboration, not an independent test.** It agrees with python on all five matched levels.

### The finding: the gain is at the bottom of the dial, and it reverses at the top

**Use `low`.** python low is 35 s and $0.38 at coverage 1.00. `high` buys nothing on this task for
2.1× the price; `max` costs **27× the money and 58× the wall-clock for identical coverage**.

**The pre-registered hypothesis was that 5.5 would NARROW Opus 5's 15.6× cost ladder. It is wrong,
and in the opposite direction — 5.5 STEEPENED it:**

| | wall low→max | cost low→max |
|---|---:|---:|
| Opus 5 python | 12.9× | 15.6× |
| **Opus 5.5 python** | **57.4×** | **26.9×** |
| Opus 5 go | 5.3× | 4.9× |
| **Opus 5.5 go** | **28.6×** | **15.3×** |

The ladder steepened because the **bottom** fell, not because the top rose. That is the useful
shape: the cheap operating points got much cheaper while `max` did not, so the penalty for leaving
the dial high has roughly doubled.

**`max` is also unpredictable, not merely expensive.** Per-run wall seconds at max: python
[1030, 1688, 3333], go [1099, 1298, 2205] — a 3.2× within-cell range, against low's [34, 34, 38].
The non-significant `max` contrasts are non-significant *because of that variance*, and the variance
is itself the operational point: a max-effort run's completion time cannot be predicted within a
factor of three.

**`default` moved.** For Opus 5, `default` (270 s) sat near `high` (380 s). For 5.5 it lands on
`medium` (83 s vs 84 s). Anyone who never passes `--effort` therefore got a much cheaper model than
the version bump alone suggests — and a different point on the curve than before.

### The confound, recorded at launch rather than discovered afterwards

The Claude Code CLI moved **2.1.197** (exp-55, the Opus 5 baseline) → **2.1.280** (this run). `claude`
IS the agent in this stack, so **agent version is confounded with model version.** It cancels within
exp-74 — all 36 runs share one CLI — but not against the baseline. So "5.5 is 2–3× cheaper at low
effort" is a **stack** claim, model plus harness, not a model claim.

One piece of evidence against it being pure harness overhead: a fixed per-run saving would appear at
every level, and it does not. python savings by level are −82 s (low), −75 s (medium), −248 s (high),
−41 s (xhigh), **+509 s (max)**. The effect changes sign. That is not the signature of a constant
overhead, though it does not rule out a version-dependent one. Settling it costs a ~$106, ~5 h re-run
of Opus 5's ladder on 2.1.280 — worth it only if the gap needs to be defensible rather than
indicative.

### Smoke test (run BEFORE the design, per CLAUDE.md)

The false-null guarded against: an `--effort` flag the new model silently ignores, making all six
arms identical and returning a confident null. Probe — Frobenius number of {17, 23, 41},
`--output-format json`, reading `usage.output_tokens_details.thinking_tokens`:

| effort | thinking | output | api time | cost |
|---|---:|---:|---:|---:|
| low | 606 | 1,894 | 17.8 s | $0.285 |
| medium | 1,172 | 2,484 | 21.5 s | $0.286 |
| high | 1,716 | 2,864 | 25.0 s | $0.303 |
| xhigh | 2,739 | 3,935 | 35.0 s | $0.334 |
| max | **15,258** | 16,656 | 129.3 s | $0.629 |

Monotone, a 25× thinking span, with xhigh→max alone 5.6× of it. The non-uniform spacing the probe
showed is exactly what the full grid then reproduced under load.

### Operational note

An orphaned `jest` process (ppid 1, 0% CPU) was found resident in a retort playpen for **18 days**
and killed before launch — it had been present through exp-64 to exp-73. This is the second instance
of the pathology CLAUDE.md documents. It held memory rather than CPU, so its effect on those runs'
timings is unknown and unrecoverable; the orphan check in CLAUDE.md caught it only because it is run
before every launch.

## exp-76 — GPT-6 Luna: the 10× price cut clears the cell its predecessor failed  — COMPLETE, 2026-09-23

**15/15 runs pass. GPT-6 Luna (`gpt-6-luna`, released 2026-09-22) scores 1.00 on python, go AND
typescript — the cell `gpt-5.6-luna` fails 0/3 — at roughly one-ninth the cost.** Routine task,
prompt `neutral`, effort `default`, n=5, judge opus-4.8, codex-cli 0.156.1.

### Why Luna and not Sol

Both shipped on 2026-09-22. Sol is the Terra-class tier, and **Terra already scores 1.00 on
everything this project measures** — testing it first would have produced another saturated grid, the
condition exp-73 named as the binding constraint on cloud work here. Luna was the one featured cloud
stack that did **not** saturate, at 0.67 on the routine task. A non-saturated baseline is rare enough
here that it decided the choice.

### The design was built around the single cell that could move

Broken out of master.db, `gpt-5.6-luna` on `rest-api-crud` is not uniformly mediocre — it is
**bimodal**:

| gpt-5.6-luna | pass | coverage | cost | wall |
|---|---|---|---|---|
| python | 3/3 | 1.00 | $0.062 | 145 s |
| go | 3/3 | 1.00 | $0.084 | 127 s |
| **typescript** | **0/3** | **NULL** | $0.116 | 186 s |

The whole of the 0.67 is TypeScript. So "is Luna 6 better" was really "**does it clear TypeScript**",
and python and go were carried as **controls** — without them, a TypeScript change could equally be
something that moved in the harness between exp-53 and today.

### Result

| gpt-6-luna, n=5 | pass | cost | vs 5.6-luna cost | wall | tokens |
|---|---|---:|---:|---:|---:|
| python | **5/5** | $0.0069 | **9.0× cheaper** | 87 s | 258 K |
| go | **5/5** | $0.0115 | **7.3× cheaper** | 147 s | 505 K |
| **typescript** | **5/5** | $0.0167 | **6.9× cheaper** | 244 s | 860 K |

**TypeScript: 5/5 against 0/3. Fisher exact two-sided p = 0.0179** — perfect separation, and
significant rather than merely suggestive because the design was sized for it. n=3 vs n=3 admits only
20 splits and could not have reported below 0.10 *even on perfect separation*; n=5 against the
baseline's n=3 gives C(8,5) = 56 and a floor of 0.018. This is the exp-63 power floor applied in
advance rather than discovered afterwards.

The controls did what controls are for: python and go stayed at 5/5, so nothing in the harness got
easier. **A cheaper model got strictly better**, which is not the usual shape of a price cut.

### How it passes TypeScript: it spends more, on a cell that costs less

The mechanism is visible in the token counts. Luna 6 is **cheaper everywhere but slower on the two
harder languages** — go 147 s vs 127 s, typescript 244 s vs 186 s. It is not a faster model; it is a
model that does *more work per task* at a price low enough that the extra work is nearly free.
TypeScript takes it 860 K tokens and 244 s — more than triple python's token count — and that is
apparently what the cell needs. Its predecessor failed the same cell in less time.

At **$0.0069–$0.0167 a run, the entire 15-run grid cost about $0.17.**

### Plumbing verified before the run, not assumed

- **Codex CLI 0.153.4 → 0.156.1.** The scan recorded that `gpt-6-sol` enters the model picker in
  0.156.x; exp-72 had already been bitten once when 0.148.0 rejected `gpt-6-astra` outright.
- **The id resolves**, confirmed with a live `codex exec -m gpt-6-luna` probe reporting
  `reasoning effort: medium` — matching the vendor's documented default.
- **Prices added to `src/retort/pricing.py` BEFORE the run**, verified against
  `developers.openai.com`'s own model pages rather than the release coverage: $0.10 in / $0.01 cached
  / $0.50 out, cache writes $0.125 = 1.25× input, so the existing `gpt-6` prefix rule carries.
  **An unpriced codex model reports $0 and silently corrupts the cost columns** — the daily scan
  flagged exactly this risk, and every cost figure above depends on having fixed it first.

### Harness defect found, and it nearly cost a data point

`retort recover` completed the mechanical rescore of one python run and then failed its
re-evaluation with **`Eval tooling preflight FAILED: evaluate-run skill not found`** — while the
skill was present at `skills/evaluate-run/SKILL.md` the whole time. `_find_skill` walks upward from
the **current working directory**, and recover's evaluation step does not run from inside the repo,
so the upward walk never reaches the repo root.

The consequence is worse than the error: the run kept its metrics but got **NULL
`requirement_coverage`**, which reads downstream as *not a pass*. Left alone it would have published
python as **4/5** — a fabricated failure in a grid that is actually perfect. Re-running
`retort reevaluate` from the repo root graded it **1.00 PASS** immediately. Filed as a to-do: the
skill lookup should resolve from the package root unconditionally, which `_find_skill` already knows
how to do as a fallback but only reaches after the cwd walk.

## exp-75 — Opus 5.5 across all thirteen languages, both tasks  — COMPLETE, 2026-09-23

**46/46 runs, 0 failed, coverage 1.00 in every cell. Opus 5.5 completes the 13 × 2 grid in a day and
is now a FEATURED stack.** Routine half n=3 across the 11 languages exp-74 had not run; hard half
n=1 across all 13. Effort `low` throughout (fixed by exp-74), prompt `neutral`, judge opus-4.8.

### Routine task — `rest-api-crud`, n=3, all 1.00

| language | cost | wall | | language | cost | wall |
|---|---:|---:|---|---|---:|---:|
| clojure | $0.41 | 46 s | | objc | $0.54 | 74 s |
| typescript | $0.42 | 48 s | | swift | $0.65 | 340 s |
| rust | $0.43 | 54 s | | cpp | $0.65 | 95 s |
| csharp | $0.43 | 51 s | | c | $0.67 | 99 s |
| elixir | $0.44 | 58 s | | python (exp-74) | $0.38 | 35 s |
| java | $0.46 | 58 s | | go (exp-74) | $0.44 | 54 s |
| erlang | $0.50 | 65 s | | | | |

**The whole thirteen-language routine grid cost about $16** — roughly what a single `max`-effort
python cell cost in exp-74.

**Rust has stopped being the hard language.** $0.43 and 54 s, indistinguishable from TypeScript. It
is the language that historically separated models here — the 80B local stack manages 0.33 on it and
Opus 4.7 scored 0.40 on the hard task largely on cells like it.

**Swift is a time outlier that is NOT a difficulty signal:** 340 s but only $0.65. It is waiting on
the Apple toolchain, not thinking harder — the token count is ordinary. Read wall-clock on swift as
build time, not as model effort.

### Hard task — `brazil-soccer-mcp`, n=1 per language, all 1.00

| language | cost | wall | | language | cost | wall |
|---|---:|---:|---|---|---:|---:|
| swift | $1.33 | 266 s | | elixir | $1.97 | 339 s |
| python | $1.40 | 210 s | | go | $1.99 | 331 s |
| clojure | $1.46 | 287 s | | c | $2.29 | 416 s |
| java | $1.48 | 251 s | | cpp | $2.30 | 429 s |
| typescript | $1.81 | 310 s | | objc | $2.46 | 499 s |
| rust | $1.84 | 308 s | | erlang | $2.73 | 741 s |
| csharp | $1.93 | 382 s | | | | |

**13/13 on the task that floors every local stack** (the 80B scores 0.00, the 35B 0.25). Opus 5 is
the only other model that has cleared all 13 hard cells.

**n=1 PER LANGUAGE IS A SCREEN, NOT A PASS-PROPORTION**, and the workspace file said so before the
run. A 1/1 is "did not fail once", not 1.00 with the weight of an n=3 cell. Thirteen hard-task
observations is in line with what the other featured cloud stacks carry in total, which is why this
is featurable — but deepen before quoting any single language's hard number as an estimate.

### The headline: same reliability as Opus 5, at about a fifth of the hard-task cost

Like-for-like, **same task, same language, same `low` effort**:

| brazil, low effort | Opus 5 | Opus 5.5 | |
|---|---:|---:|---|
| python | $8.14 · 1121 s | **$1.40 · 210 s** | 5.8× cheaper, 5.3× faster |
| go | $7.03 · 971 s | **$1.99 · 331 s** | 3.5× cheaper, 2.9× faster |

**A caution about the generated board's `Hard: $` column, which reads $26.48 for Opus 5 against
$1.92 for Opus 5.5 — that is NOT a 13.8× result.** Opus 5's mean pools its whole effort ladder from
exp-55, including `max` cells that cost $85; Opus 5.5's pools only `low`. The honest comparison is
the like-for-like table above: **3.5–5.8×.** The same caveat applies to the Easy column in the other
direction — Opus 5.5's $1.41 is inflated by exp-74's `max` cells, when its actual low-effort routine
cost is $0.38–0.67.

### Pre-flight verification that earned its keep

**The Apple languages are in this grid because the toolchain was checked before the design was
written**, not assumed. exp-56 had to exclude swift and objc: `xcode-select -p` pointed at
CommandLineTools, so `xcodebuild` and XCTest failed and either language would have scored a
**harness false zero indistinguishable from a model capability wall**. Verified 2026-09-23:
`xcode-select -p` → `/Applications/Xcode.app/Contents/Developer`, Xcode 26.6, Swift 6.3.3. Both
languages then passed 3/3 routine and 1/1 hard — results that would have read as capability walls on
the old host configuration.

### Operational note — an avoidable self-inflicted risk

Mid-run, a `brew upgrade --cask codex` (for exp-76) triggered a Homebrew auto-update that **removed
`python@3.14` entirely**, breaking the venv interpreter retort runs from. The in-flight experiment
survived only because a running process keeps its unlinked binary mapped; any new `retort`
invocation, or a scoring subprocess needing the interpreter, would have failed — and a scoring
failure is indistinguishable from a model failure in the numbers. Reinstalled to the identical
3.14.7, so no package rebuild was needed, and the run's log shows no errors. **The lesson is the
CLAUDE.md one restated for toolchains: do not upgrade the machine while an experiment is running.**

## exp-77 — Sonnet 5.5 across the effort ladder  — COMPLETE, 2026-09-29

**Design:** exp-74 cell for cell — `claude-sonnet-5-5 × effort{low, medium, default, high, xhigh,
max} × language{python, go}` on `rest-api-crud`, neutral prompt, n=3 → 36 runs, judge opus-4.8, CLI
2.1.284 (2.1.282 did not know the model id and mis-priced it ~1.9× high). Ran **un-isolated** (the host
MCP config was still inherited — see exp-78).

**Result: 35/36 pass;** the one miss is a go/`max` run killed at the 90-min timeout (`crashed`), not a
wrong answer. Against Opus 5.5 (exp-74), same cell:

| effort | python $ · s (Sonnet 5.5) | python $ · s (Opus 5.5) | go $ · s (Sonnet 5.5) | go $ · s (Opus 5.5) |
|---|---|---|---|---|
| low | $0.18 · 34 s | $0.38 · 35 s | $0.20 · 45 s | $0.44 · 53 s |
| medium | $0.19 · 34 s | $0.59 · 83 s | $0.21 · 62 s | $0.71 · 135 s |
| default | $0.19 · 37 s | $0.59 · 82 s | $0.21 · 80 s | $0.65 · 91 s |
| high | $0.27 · 69 s | $0.79 · 131 s | $0.29 · 106 s | $0.86 · 138 s |
| xhigh | $0.74 · 254 s | $3.04 · 675 s | $0.77 · 245 s | $1.83 · 371 s |
| max | $12.11 · 3100 s | $10.26 · 2016 s | $9.56 · 3581 s | $6.75 · 1533 s |

* **low → high: 2.1-3.4× cheaper than Opus 5.5** — at or beyond the 2× list-price ratio, so the
  hypothesis that a smaller model would spend enough extra tokens to erode the price gap is NOT
  supported there.
* **`default` sits on `medium`** in cost and time (python $0.19 / 37 s), despite `high` being its
  documented default.
* **`max` is the exception: dearer AND slower than Opus 5.5 `max`** (126-165 turns), and one go run
  did not finish in 90 min. Never run Sonnet 5.5 at `max`.
* Not featured: 2 languages on 1 task (`KNOWN_NONFEATURED` in `reporting/optimal.py`). **Next if
  pursued:** the 13×2 grid at `low`.

## exp-78 — does isolating the claude agent from the host's config change results?  — COMPLETE, 2026-09-29

**Design:** exp-77's low/medium/default/high × {python, go} cells (n=3, 24 runs) re-run with ONLY the
isolation changed (`--strict-mcp-config`, empty `--mcp-config`, `--setting-sources project,local`;
commit `1e6c8437`). Same CLI (2.1.284), same model, judge un-isolated so coverage pools.

| arm | n | pass | coverage | tokens | cost | wall | turns | first-turn prompt | MCP tools |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| inherited (exp-77) | 24 | 24 | 0.86 | 0.180 M | $0.217 | 58 s | 5.6 | 33.9 K | 416 |
| isolated (exp-78) | 24 | 24 | 0.85 | 0.104 M | $0.132 | 37 s | 5.3 | 18.8 K | 0 |

**The inherited host config cost Sonnet 5.5 +43% tokens, +39% cost and +36% wall-clock, with no
effect on pass or coverage.** Every isolated run's init event lists 0 MCP tools; the inherited arm
was not even stable (446 tools in 32 of exp-77's runs, 438 in two). This is what motivated
`agent_context` as a derived factor (`c09d7f95`) and the exp-79..82 re-runs.

## exp-79..82 — isolated re-runs of the experiments that inherited the host config  — COMPLETE, 2026-10-18 (exp-81 rescoped)

**Design:** new directories, originals untouched; each copies its original's workspace and changes
only the isolation (Claude: as exp-78; Codex: a fresh per-run `CODEX_HOME` holding only `auth.json`).
Queued by a driver on 2026-09-30. **exp-79 (Opus 5.5) and exp-80 (Fable 5.1) completed; exp-82
completed its two routine sub-dirs and 1 of 6 brazil-73 runs; all of exp-81 (Codex GPT-5.6 brazil-57
to -60) and the rest of brazil-73 stopped cleanly on the Codex usage limit** with 0 runs recorded —
resumable with `--resume`. Isolation verified in every completed run: 0 MCP tools / 0 MCP calls; Claude
first-turn prompt ~19.6 K (originals 48-52 K).

| re-run (matched cells) | n orig → iso | pass orig → iso | coverage | tokens | cost | wall |
|---|---|---|---|---:|---:|---:|
| exp-79 Opus 5.5 · rest-api-crud | 57 → 57 | 57/57 → 57/57 | 0.94 → 0.94 | -55% | -8% | +39% |
| exp-79 Opus 5.5 · brazil | 13 → 13 | 13/13 → 13/13 | 0.99 → 0.99 | -11% | +49% | +94% |
| exp-80 Fable 5.1 · rest-api-crud | 24 → 24 | 24/24 → 24/24 | 0.93 → 0.92 | -79% | -49% | -48% |
| exp-82 GPT-6 Astra · rest-api-crud | 11 → 12 | 11/11 → 12/12 | 0.92 → 0.92 | -23% | -20% | -1% |
| exp-82 GPT-6 Luna · rest-api-crud | 15 → 15 | 15/15 → 15/15 | 0.81 → 0.80 | -57% | -44% | -22% |
| exp-82 GPT-6 Astra · brazil | 3 → 1 | 3/3 → 1/1 | 0.94 → 0.96 | -28% | -17% | -1% |

* **Pass and coverage unchanged everywhere** — as hypothesised.
* **Fable 5.1 and the Codex GPT-6 models got cheaper**, by 17-49%, consistent with exp-78.
* **Opus 5.5 did NOT, and that is not isolation.** Its isolated runs wrote a median **77% more output
  tokens on brazil and 59% more on the routine task** at the same `low` effort and the same turn count,
  doubling API time. They ran on CLI **2.1.284** (originals: 2.1.280). exp-83's isolated Opus 5.5
  runs on CLI 2.1.287 two days later produced the *original* volume (brazil low python ~28 K output vs
  exp-75's 26 K and exp-79's 63 K; go 41 K vs 42 K vs 93 K). So exp-79's cost/time reflect that CLI
  release or that day, not the isolation; its pass/coverage stand. **The hypothesis that Opus 5.5's
  true advantage over Opus 5 is larger than published is untested** by this run.
* exp-82 rest-api-crud-72 python rep2 first recorded as a gate failure (test_coverage 0); `retort
  diagnose` classified it TOOLING (tests run, 98% coverage) and `retort recover` restored it;
  re-judged with the workspace's own judge (opus-4.8) after `recover`'s default second opinion used
  the CLI-default model.
* master.db pools these with the originals (each row keeps its `agent_context` label), so Opus 5.5's
  hard-task board cells now average exp-75 with exp-79's inflated CLI-2.1.284 costs.

**Finished 2026-10-17/18 under a narrower Codex scope.** The user restricted Codex to `low` effort and
Luna/Terra models (Codex bills the ChatGPT subscription; one brazil run used a whole ~5 h window), so
exp-81 was cut to **brazil-60 = Terra at `low`, 11 languages** — no longer like-for-like with exp-60,
which ran at the owner's configured effort; brazil-57/58/59 (5.6 Luna, Sol, Terra-ultra) were removed
before any run. **brazil-60: 3/11 after recovery** — 8 complete the spec (coverage ≈1.0) but fail the
factual gate (answers wrong), the same failure mode as the original exp-60, so isolation did not
change it. **exp-82 brazil-73 (Astra): 5/5 completed** of 6 (stopped there under the new scope).

## exp-83 — Dave Farley's own ATDD skill vs the neutral prompt on brazil  — COMPLETE, 2026-10-04

**The gap:** every ATDD result before this (exp-13/16/18/19/20/32) used `ATDD`, *our* paraphrase of
Farley's CD guide — it tested our summary of the method, not the method. Dave Farley's CD.Training ATDD
course ships as a Claude Code plugin (`msec@cd-training` 0.6.0, commit `83e4dacc`), a thin client that
pulls the course lessons from an OAuth-protected MCP server (`msec-mcp-production.fly.dev`), signed in
on the **paid** tier (`disclosure: full`).

**Design:** task `github://adrianco/brazil-bench-neutral` (BDD stripped, so the methodology comes only
from the prompt, as exp-13). `language[python, go, typescript] × effort[low, high] ×
prompt[neutral, atdd-skill]`, `claude-opus-5-5`, n=2 → **24 runs, all completed**. Prompt level
`atdd-skill` ([`prompts/atdd-skill.md`](../prompts/atdd-skill.md)) tells the agent to invoke
`msec:atdd-build` and follow its 4-layer workflow (spec → DSL → protocol driver → implementation),
headless. Workspace: `experiments/adrianco/experiment-83-atdd-skill/brazil/`.

**Harness (new for this run):** the claude agent runs isolated (no host plugins/MCP servers). A
plugin prompt level adds back EXACTLY its plugin (`--plugin-dir`) and the MCP servers its own
manifest declares (`playpen/prompt_plugins.py`) — probed 2026-10-01: `--plugin-dir` alone loads the
skills but `--strict-mcp-config` drops the server, so the skill silently cannot reach the course.
`retort run` preflights `list_catalog` at the paid tier before any cell; provenance records the
plugin version, install commit and server URL.

**New response `atdd_review`** (`scorers/atdd_review.py`): Dave's own `msec:atdd-review` skill grades
each finished workspace — both arms — isolated, on a copy, with criteria it fetches from the course.
Categories A-G (spec quality, 4-layer architecture, isolation, DSL, protocol drivers, intermittency,
releasability) rated 0-4; score = sum/28. Reviewer `claude-opus-4-8`, fixed, never the model under
test. NULL (never a guess) if the review did not invoke the skill or fetch course content: all 24
reviews invoked it, fetched ~20 course items each, and saw `disclosure: full`.

**Hypothesis (recorded before running):** pass-proportion flat (brazil near-saturated for a frontier
model — the owner's expectation too), so this is a **baseline**; the skill costs more tokens/turns,
scores far higher on ATDD conformance, and leaves lower unit coverage.

### Result — reliability flat, conformance transformed, about +33% cost

| cell (n=2) | atdd_review | test_coverage | cost | wall | tokens | turns |
|---|---:|---:|---:|---:|---:|---:|
| python · low · neutral | 0.43 | 0.92 | $1.11 | 245 s | 0.67 M | 15 |
| python · low · **atdd-skill** | **0.77** | 0.96 | $1.13 | 218 s | 0.89 M | 20 |
| python · high · neutral | 0.50 | 0.94 | $4.23 | 904 s | 4.27 M | 40 |
| python · high · **atdd-skill** | **0.96** | 0.97 | $5.89 | 1239 s | 7.90 M | 73 |
| go · low · neutral | 0.52 | 0.86 | $1.55 | 366 s | 1.18 M | 23 |
| go · low · **atdd-skill** | **0.80** | 0.89 | $0.76 † | 144 s † | 0.53 M † | 15 |
| go · high · neutral | 0.59 | 0.87 | $5.49 | 1117 s | 6.58 M | 51 |
| go · high · **atdd-skill** | **0.96** | 0.88 | $7.47 | 1473 s | 10.01 M | 70 |
| typescript · low · neutral | 0.50 | 1.00 | $1.24 | 276 s | 0.85 M | 19 |
| typescript · low · **atdd-skill** | **0.75** | 1.00 | $1.28 | 265 s | 1.22 M | 26 |
| typescript · high · neutral | 0.59 | 1.00 | $4.15 | 858 s | 4.27 M | 40 |
| typescript · high · **atdd-skill** | **0.96** | 1.00 | $6.33 | 1271 s | 8.22 M | 73 |

† One go/low/atdd-skill run passed only on its repair attempt; the harness records only the repair's
cost and time. Its first attempt ($1.60, 349 s) was a harness false-fail — see below.

* **Reliability: flat, as predicted.** requirement_coverage 1.00 in all 24 runs; every run passed.
  brazil does not discriminate the arms on Opus 5.5 — a harder task is needed for that question.
* **ATDD conformance: 0.52 → 0.87 mean.** At high effort the skill scores **0.96 in all six runs**
  (every language, both replicates); neutral never exceeds 0.61. The gain is concentrated where
  Dave's method is most specific — per-category means, neutral → skill:

  | A spec | B 4-layer | C isolation | D DSL | E protocol driver | F intermittency | G releasability |
  |---:|---:|---:|---:|---:|---:|---:|
  | 2.00 → 3.58 | **1.42 → 3.75** | 2.50 → 3.08 | **0.92 → 3.58** | 1.67 → 3.58 | 2.42 → 2.83 | 3.67 → 3.92 |

  Neutral Opus 5.5 writes acceptance tests unprompted (12/12) and keeps them honest (G 3.67), but
  without a DSL or protocol-driver layer. The one category the skill barely moves is F: its suites
  assert wall-clock budgets on the real dataset, which the reviewer flags as an intermittency risk.
* **Effort matters only with the skill:** atdd-skill 0.77 (low) → 0.96 (high); neutral 0.48 → 0.56.
* **Cost: +33% for the arm** ($35.54 neutral vs $45.75 + $1.60 first attempt = $47.35 skill). At low
  effort it is a wash ($1.13-1.28 vs $1.11-1.55); at high effort +36-53% cost, 1.5-1.9× tokens,
  1.4-1.8× turns, 1.3-1.5× wall-clock — the 4-layer scaffolding is real work.
* **Coverage: level** (0.95 skill vs 0.93 neutral) once the scorers count the server process the
  tests start — both Go and Python originally under-counted the skill arm; see below.

### Harness false-fail found and fixed: Go and Python coverage were blind to ATDD protocol drivers

go/low/atdd-skill rep 1 completed with a passing suite (`go test ./...` → `ok brsoccer/acceptance`)
yet scored **test_coverage 0.0%**, which the gate reads as "tests did not run" — so it was failed and
sent to repair, recording a half-credit second-try pass. Its only tests `go build` the server and
drive it over stdio as a subprocess (Dave's protocol-driver pattern), and in-process coverage counts
none of that. **The coverage scorer was biased against exactly the method under test.**

Fixed in `scorers/test_coverage.py` (`_go_integration_profile`): when a module starts a subprocess
anywhere, each test package is compiled with `go test -c` and run directly with `GOFLAGS=-cover` and a
private `GOCOVERDIR`, so the tests' own `go build` emits an instrumented binary that writes its
counters on exit; the result is merged block-wise with the normal `-coverpkg=./...` profile. (Both
obvious routes fail, probed on go 1.26: `go test` overrides `GOCOVERDIR` whenever coverage is on, and
puts `GOROOT/bin` first on the tests' PATH so a `go` shim is bypassed.) The false-failed attempt now
scores 86.9%; go/high/atdd-skill went 0.38/0.47 → 0.87/0.88. All 8 go runs were rescored
(`retort rescore --languages go --metrics test_coverage`). The second-try flag on that cell is left as
recorded — retort has no supported way to promote a superseded first attempt, and the DB is not
hand-edited — so read go/low/atdd-skill as **2/2 genuine passes, one recorded as a repair**.

**Python had the same blind spot** (fixed 2026-10-04): the skill's suites launch the server with
`sys.executable -m <pkg>` and drive it over stdio, so pytest-cov saw only the test process — a suite
measured 67% in-process, 97% with the server counted. When a test-side file starts a subprocess the
scorer now passes pytest-cov an rc with coverage's `[run] patch = subprocess` (coverage ≥ 7.10),
carrying the project's own `.coveragerc` settings. All 8 python runs rescored: skill 0.41-0.67 →
0.96-0.97; neutral moved a little too (0.86-0.95 → 0.91-0.95), since some neutral suites also start
the server. Python wasn't failed by the gate — its in-process coverage was never 0 — so only the
numbers changed.

Also fixed: `retort aggregate` silently dropped `atdd_review` (fixed column list); it is now a
master.db column.

### What this does and doesn't say

* It replaces the old reading "ATDD is the worst prompt": that was *our paraphrase* on *weak* models
  near their edge (exp-19: the 35B, ATDD 0.00). Dave's actual method, on a frontier model, costs
  nothing in reliability and buys a test architecture the course's own reviewer rates 0.96.
* It does not show the skill improves *reliability* — brazil is saturated. The next step is the same
  design on a task Opus 5.5 does not clear, or on a weaker model where exp-19 saw ATDD hurt.
* One reviewer, from the course itself, grading against the course's criteria: `atdd_review`
  measures conformance to Dave's method, by design — not general test quality.

## exp-84 — Haiku 5.5 across the effort ladder  — COMPLETE, 2026-10-17

`claude-haiku-5-5` (released 2026-10-07) × effort{low, medium, high, xhigh, max, default} × {python, go}
on `rest-api-crud`, n=3, isolated — exp-77's cells exactly. **36/36 at coverage 1.00.** The
pre-registered hypothesis — that a small model would make pass-proportion a live response — was
**wrong**: the routine task saturates even Haiku.

| effort | python $ / s | go $ / s |
|---|---:|---:|
| **low** | **$0.011 / 54 s** | **$0.013 / 98 s** |
| medium | $0.020 / 102 s | $0.021 / 98 s |
| default (= medium) | $0.022 / 122 s | $0.022 / 99 s |
| high | $0.029 / 146 s | $0.035 / 160 s |
| xhigh | $0.056 / 307 s | $0.058 / 255 s |
| max | $0.288 / 445 s | $0.472 / 596 s |

**`low` is the operating point** — ~9× below Sonnet 5.5 and ~28× below Opus 5.5 (both isolated) at 2–3×
Sonnet's wall-clock. Max is tame next to the large models ($0.29–0.47, 7–10 min vs Sonnet 5.5's $5–18,
26–63 min). **Harness trap caught first:** CLI 2.1.287 did not know the id and priced it at
`costBasis: unknown`, ~40× list; 2.1.302 matches list to 5 decimals.

## exp-85 — GPT-6 Luna at low across all thirteen languages (routine)  — COMPLETE, 2026-10-18

Codex, isolated (fresh per-run `CODEX_HOME`), codex-cli 0.163.0. Replaced a planned GPT-6.1 Sol ladder
after the user restricted Codex to low effort + Luna/Terra (and codex-cli 0.156.1 rejected
`gpt-6.1-sol` on a ChatGPT account). **33/39 after `retort recover`** — `diagnose` classified all 7
original failures GENUINE (one then passed on rescore). Misses are the language tail: **csharp 1,
elixir 1, erlang 1, objc 2, swift 2**; every pass at coverage 1.00. **$0.34 for all 39 runs** (~$0.009
a run, 71 s). Two observed causes: Apple-language agents wrote their own test scripts that pass when run
directly but not through the language's standard test command; and Codex's `workspace-write` sandbox
refused to bind a local port, so HTTP integration tests could not run.

## exp-86 — Haiku 5.5 at low across all thirteen languages, both tasks  — COMPLETE, 2026-10-18

Copied cell for cell from exp-79 (Opus 5.5's isolated grid), model swapped; n=3 on both halves.
**76/78** — routine 38/39 (csharp 2/3), brazil 38/39 (c 2/3). Opus 5.5 (exp-79) was 39/39 + 13/13.

| | Haiku 5.5 low | Opus 5.5 low (exp-75 / exp-79) |
|---|---:|---:|
| routine, per run | **$0.025**, 118 s | $0.51 / $0.47, 90 / 118 s |
| brazil, per run | **$0.33**, 472 s | $1.92 / $2.86, 367 / 711 s |
| total | $13.81 for 78 runs | |

* **Routine 8–30× cheaper than Opus 5.5 by language** ($0.011 rust/go … $0.085 c), similar wall-clock in
  the mainstream languages, ~1.5× slower in erlang/c.
* **Brazil 6–9× cheaper** but no faster. Its peak context reached **226 K**, so long sessions cross Haiku's
  **100 K-prompt tier (5×)** — as pre-registered; elixir ($0.71) and erlang ($0.54) are the dearest cells.
* **Hypothesis wrong again in Haiku's favour:** the niche languages did not floor; the two misses are
  in csharp and c.
* Makes Haiku 5.5 the leading candidate for the **cheapest featured stack** on both tasks.

## exp-71 — does 4bit-DWQ's stall-elimination survive the HARD task?  — SCREEN COMPLETE, 2026-10-18

Qwen3-Coder-30B-A3B, plain `4bit` vs `4bit-DWQ` × {python, go} on brazil-soccer-mcp, oMLX + **Hermes
v0.22.2** (upgraded from 0.20.5 that day), exp-69's presets. Planned at n=5; **cut to an n=1 screen**
mid-run (user: never high reps on a slow run of a new stack) after a cell took ~40–60 min. 4 runs, each
with its self-repair second chance. **Pass 0/4, as pre-registered** — the response was the stall rate.

| cell | agent time (both attempts) | outcome |
|---|---:|---|
| 4bit · python | 12 s | exited at once: emitted its tool call as **text** (`<function=read_file>`), which Hermes takes as a final answer — the same mode seen on 0.20.5 in exp-69 |
| 4bit · go | 3847 s | tests never ran; one attempt ≥ 32 min — **probably a stall-guard kill** |
| DWQ · python | 600 s | **req-coverage 0.83**, tests ran (coverage 0.49) — no stall possible (< 25 min) |
| DWQ · go | 1474 s | tests never ran — **no stall possible** (both attempts < 25 min combined) |

**Reading, as a screen:** DWQ stalled **0 of 2** on the hard task, consistent with exp-68/69's 0/20 on
routine; plain 4-bit failed by two pathologies (instant text-tool-call exit, and a likely stall). n=1
cannot confirm the effect transfers; deepen only if the hard-task stall rate becomes decision-relevant.
**Harness gap found:** the stall guard's kill reason lives only in the in-memory `RunArtifacts.stderr` and
is overwritten when the self-repair second chance runs, so the first attempt's stall/timeout cause is
not persisted anywhere — stalls here had to be inferred from durations. Queued as a harness to-do.
**Hermes v0.22.2 smoke** first caught a missing `snowballstemmer` on Python 3.11 (every tool call failed);
fixed before the screen ran.
**Addendum 2026-10-19 — what the plain-4-bit go "stall" actually was.** oMLX's log for that run shows three
gaps of 18–19 min, and each is ONE completion that ran to the **32,768-token cap** (`32768 tokens in
1110 s`), then the agent continued: **runaway degenerate generation**, the plain-4-bit pathology. That is
genuinely unproductive, unlike exp-89's ThinkingCap (a real tool-calling turn every 2–4 min, killed as a
false stall). So this cell's failure stands, and the exp-64–69 stall counts very likely do too — a runaway
generation writes neither output nor a per-turn session record, so even the fixed guard (exp-89) still
correctly sees no progress.

## exp-87 — Qwen3.8-27B (dense, 4-bit MLX) routine screen  — STOPPED AFTER ONE CELL, 2026-10-18

`mlx-community/Qwen3.8-27B-4bit` (16 GB, `qwen3_5`, native 262,144 context, thinking ON by default in
its chat template) on oMLX + Hermes v0.22.2, exp-71's presets, n=1 screen planned for python/go/ts.
**Python hit the 60-min hard wall** (3602 s, recorded crashed). It wrote a complete app + tests by ~20
min in — scored as killed: test coverage 0.98, defect 0.95, maintainability 1.00, idiomatic 0.88 —
and then **never declared itself done**. The model can do the work; it does not stop, consistent with
Qwen3.8's long reasoning traces (the Junie note: "with reasoning on, tasks run ~4× slower"). Stopped by
hand rather than spend ~3 more hours confirming it on go/typescript (screen rule). Follow-up: exp-88,
**ThinkingCap-Qwen3.8-27B** (same model, fine-tuned for ~37% shorter traces, first-party DWQ build).

**Disk trap hit mid-run:** oMLX's paged-SSD cache was uncapped (`ssd_cache_max_size: "auto"`), had
reached **93 GB** and pushed free disk to 33 GB (retort warns under 40). Cleared between cells (→ 95 GB
free) and capped with `--paged-ssd-cache-max-size 10GB` in the stack presets — the setting
optimal-blog already recommends but this host had never applied.

## exp-88 — ThinkingCap-Qwen3.8-27B (DWQ): the shorter-trace fine-tune terminates  — COMPLETE, 2026-10-19

`bottlecapai/ThinkingCap-Qwen3.8-27B-MLX-4bit-DWQ` (21 GB, first-party) on oMLX + Hermes v0.22.2, exp-87's
stack with the model swapped, `rest-api-crud`. Ran as an n=1 python screen (it terminated and passed in
20 min, 22 turns, where its base model exp-87 hit the 60-min wall), widened to go/typescript at n=1
(both passed), then **deepened to n=3**. **9/9 completed at requirement coverage 1.00**, after one
typescript run was restored by `retort recover` (diagnose: TOOLING — a scoring artefact on code whose
tests pass); that run passed only on the self-repair second chance.

| language | n | pass | mean / range s | 80B (exp-38, ctx 0.9) mean s |
|---|---:|---:|---:|---:|
| python | 3 | 3/3 | 1361 (1191–1482) | 333 |
| go | 3 | 3/3 | 2185 (1648–2859) | 619 |
| typescript | 3 | 3/3 (1 on 2nd try) | 1518 (796–2313) | 973 |

**Featured** as the free local stack for a 32 GB machine: 21 GB vs the 80B's ~45 GB, and 1.00 vs the
35B's 0.72/0.75 at the same ~20 GB footprint — but **1.5–3.6× slower than the 80B**, so it is listed after
the 80B and routing ties go to the 80B. Not measured on the hard task or the niche languages.
**Reporting gap surfaced:** `report optimal`'s pass rule counts a second-chance pass as a full pass,
while `aggregate` documents it as half credit — queued as a harness decision.

## exp-89 — ThinkingCap's reach: rust, java and the hard task  — COMPLETE, 2026-10-19

Same stack as exp-88 (ThinkingCap-Qwen3.8-27B DWQ, 21 GB, oMLX + Hermes v0.22.2). Screened at n=1, the two
passing routine cells deepened to n=3.

| cell | result | 80B on the same cell |
|---|---|---|
| routine **java** | **3/3**, ~38 min a run | near-miss — **first local stack to clear java** |
| routine **rust** | **2/3**, ~33 min; the miss was a genuine runaway generation (one request generating 24 min, aborted) | 0.33 |
| hard **python** | **too slow** — first attempt a FALSE STALL (killed at exactly 25 min while making a tool-calling turn every 2–4 min); re-run on the fixed guard reached the **90-min wall still building** (1,654 lines across data/normalize/engine/mcp_server, no tests yet) | 0.00 |

**Two harness fixes / findings.** (1) **Stall guard false positive, fixed** (`6348a1c9`): it watched only agent
stdout and workspace files, both silent for a slow Hermes agent; it now also watches Hermes's per-turn
`state.db-wal`. Checked against exp-71: that experiment's plain-4-bit "stall" was three runaway generations
to the 32K-token cap, so earlier stall counts stand. (2) **A crashed resume does not refresh the archive:**
the re-run's 1,654 lines exist only in its playpen, because `rep1-failed` from the earlier attempt is kept
and its all-zero scores still stand — queued as a harness to-do.

## exp-91 — Holo4-35B-A3B (official Q4_K_M GGUF, llama.cpp): fastest local stack, unsettled  — COMPLETE, 2026-10-19

H Company's agentic post-train of exactly our 35B's base, the first real run of retort's llama.cpp backend
(exp-90's Nemotron never got past the kernel gap). Probe: 1,334 tok/s prefill, 80.6 tok/s generation,
structured `tool_calls` via `--jinja`. Screened n=1 (3/3 first-try passes), deepened to n=3.

| language | pass | mean s | notes |
|---|---|---:|---|
| python | **3/3** | 141 | ~⅓ of the 80B's 333 s — fastest local result measured |
| go | 1/3 | 423 | rep1 passed (1.00) then was **re-judged 0.92** by `recover` (#60); rep3 crashed when **llama-server exited mid-session** (log: `cleaning up before exit…` at 36,954 tokens) and was recorded with an empty error (#59) |
| typescript | 2/3 (one on the 2nd attempt) | 383 | rep3 genuine: tests did not run |

**Not featured.** Python alone is clean; the Go/TypeScript cells mix a serving death and a re-judgement flip,
so they need re-measuring on a stable server before Holo4 can be compared fairly with the 35B (0.72/0.75)
or the 80B. Its speed alone makes that worth doing. A session restart also killed the server once (go rep1's
first attempt), which `--resume` re-ran.

## exp-92 — GPT-6.1 Terra at low effort: 13/13 languages at n=1  — SCREEN COMPLETE, 2026-11-08

The scan found this model on 2026-11-06. Run via Codex (codex-cli 0.167.0) at **low** effort, isolated
(fresh CODEX_HOME), on the routine task across all 13 languages at n=1. It is priced in `pricing.py` at
$1 / $0.05 cached / $5 out, from OpenAI's model page, before any cell ran.

**Result: 13/13 pass.** Median **$0.045** and about **2 min** a run. The range is $0.034 (python) to
**$0.161 (csharp, 1.84M tokens, 7 min)**, the one outlier. Against the same task:

| | pass (cells at 1.0 of 13) | typical cost/run |
|---|---|---|
| **GPT-6.1 Terra, low** (exp-92, n=1) | **13/13** | $0.04–0.06 |
| GPT-5.6 Terra, default | 12/13 (swift 0) | $0.14–0.42 |
| GPT-6 Luna, low (exp-85, n=3) | 8/13 (erlang 0.00; elixir, objc, swift 0.33; csharp 0.67) | ~$0.01 |
| Haiku 5.5, low (exp-86, n=3) | 12/13 (csharp 0.67) | $0.01–0.09 |

That is about 5× cheaper than 5.6 Terra for at least the same reliability. The hypothesis held, except
that the predicted niche-language misses did not happen. **Not yet on the board** at n=1: exp-93 deepens
csharp and the four Luna-failure languages to n=3.

**Two harness bugs found and fixed.**
1. **#63:** #57's cost check flagged every Codex run `cost_unverified`. It accepted only the Claude CLI's
   `list` basis, and Codex records `list-price-per-token`. The 13 wrong flags were removed.
2. **#64:** the python cell scored test_coverage 0 live on both attempts. The archive rescored at 0.98 and
   was recovered by `retort recover`, which makes it a TOOLING failure. The likely cause is a reused agent
   venv that got pytest but not `requirements.txt`. That path now gets the project deps; the root cause is
   unconfirmed.


## exp-93 — GPT-6.1 Terra deepen: csharp + four niche languages to n=3  — COMPLETE, 2026-11-08

Same stack as exp-92, 2 more runs each in csharp, erlang, elixir, objc and swift. **Erlang, elixir, objc and
swift: 3/3 each** at \$0.04–0.06 and ~2 min, where Luna 6 at low scores 0.00–0.33. **csharp: 3/3 pass, credit
2.0/3.** Both exp-93 csharp first attempts were zeroed live as "tests did not run" and passed on the second
chance. The cause was a scorer bug, not the model: with the app's `Books.csproj` at the root and the suite in
`tests/Books.Tests.csproj`, the C# scorer ran `dotnet test` on the app project, which has no tests (#65,
fixed). An archive scan found the same layout in **exp-86 Haiku 5.5 csharp rep1**, which was rescored and
judged a pass (Haiku routine csharp 0.67 → 0.83), and in exp-60 brazil csharp rep1, which still fails on
rescore (genuine).

**Hypothesis:** held on all five (3/3). The csharp token spike did not repeat cleanly: 1.84M, 1.43M and
0.79M tokens.

**Board change (featured 2026-11-08):** GPT-6.1 Terra (codex, low) is the cheapest qualifying stack for routine
**c** (n=1, \$0.04 vs Haiku's \$0.09) and **objc** (n=3, ties Haiku at \$0.04). GPT-5.6 Terra keeps routine
csharp (1.00 at n=1, \$0.26). 6.1 Terra's csharp (0.67) and python (0.50) credit is understated by the
half-credit rule applied to scorer-caused retries.


## exp-94 — Fable 5.2 screen on exp-65's matched cells  — COMPLETE, 2026-11-12

`claude-fable-5-2`, low effort, rest-api-crud, n=1, on the four cells exp-65/exp-80 ran Fable 5.1 at low (python/neutral,
rust/neutral, go/none, typescript/none). Claude Code 2.1.322, isolated (empty MCP config, project settings only). Smoke test
first: the id is accepted with `costBasis: list`, the reported cost matches list exactly, and `--effort` reaches the model
(0 vs 4,998 thinking tokens, low vs max).

**4/4 pass.** Against 5.1 at low from **exp-80** (isolated, Claude Code 2.1.284, n=3 per cell):

| cell | cost 5.1 → 5.2 | seconds 5.1 → 5.2 | K tokens 5.1 → 5.2 | test coverage 5.2 |
|---|---|---|---|---|
| python | \$0.65 → \$0.62 (−5%) | 56 → 67 | 89 → 160 | 0.92 |
| go | \$0.69 → \$0.67 (−2%) | 55 → 72 | 74 → 125 | 0.73 |
| rust | \$0.75 → \$0.67 (−11%) | 71 → 71 | 76 → 125 | 1.00 |
| typescript | \$0.63 → \$0.52 (−17%) | 53 → 49 | 99 → 120 | 1.00 |

**Hypothesis:** half held. 5.2 passed 4/4, but per-run cost fell only 2–17%, less than the 20% per-token price cut,
because 5.2 used 1.2–1.8× the tokens. It was no faster (three cells slower or equal). n=1 per cell, so these are screen
numbers.

**Correction, same day.** The first version of this write-up compared against *all* 5.1 low rows, which pooled exp-65's
contaminated runs (host MCP servers and plugins leaked into the agent; withdrawn 2026-10-04) with exp-80's isolated
re-run, and reported 5.2 as 31–49% cheaper and faster on every cell. Against the isolated rows alone that does not hold.
The pooling was the mistake: `model + effort` is not enough to pick a baseline when an experiment has been superseded.

**Contention note:** the daily candidate scan (a scheduled Claude session) started at 16:05:41Z, about 13 s before the
typescript agent finished. Contention can only slow a run, so typescript's 49 s is an upper bound; tokens and cost are
unaffected.


## exp-95 — Fable 5.2 on the other nine languages  — COMPLETE, 2026-11-12

Same stack as exp-94, neutral prompt, n=1, on java, clojure, erlang, elixir, csharp, c, cpp, swift and objc. **9/9 pass**,
first attempt each, test coverage 1.00 on all nine. With exp-94, **Fable 5.2 at low is 13/13 on the routine task, mean
\$0.94 and 108 s a run.** The mainstream and BEAM languages cost \$0.67–0.85 (erlang \$1.21, 699K tokens); c, cpp,
swift and objc cost \$1.18–1.57 and 2.4–3.1 min.

**Hypothesis:** held (9/9). The predicted expensive cells were c, cpp, swift and objc, not csharp (\$0.74).

**Board:** not featured, and it changes no recommendation. On the routine task it is never the cheapest qualifier:
Haiku 5.5 and the GPT Terras clear the same cells at \$0.04–0.26. It has no hard-task data, which is where a frontier
model could earn a place. Its 5.0 comparison is not clean either: Fable 5.0's routine rows ran at default effort and before
agent isolation.

**Contention note:** the daily scan session was alive throughout but idle (0.1% CPU, apparently waiting on a prompt).

**Next:** exp-70 (the 13×2 grid on 5.1) is superseded by 5.2. The open question is the hard task: brazil-soccer-mcp on 5.2
at low, where Opus 5.5 at low costs \$1.33–2.73 a cell and Fable 5 about \$10.47.

## exp-96 — Holo4-35B-A3B re-measure on llama.cpp 0.9.0 + Hermes v0.23.0  — COMPLETE, 2026-11-13

**Intent:** settle exp-91's go (1/3) and typescript (2/3) cells, which were muddied by a server exit (#59)
and a re-judgement flip (#60), on a stable server. Stack as exp-91 except port 8081 (#66) and two version
bumps: llama.cpp 0.7.0 → 0.9.0 and Hermes v0.22.2 → v0.23.0. Settings verified on the server: temp 0.6,
top_p 0.95, top_k 20, repeat 1.0, n_ctx 262144. Hermes' resolver confirmed 262144.

| cell | result | notes |
|---|---|---|
| python (smoke, n=1) | pass, 140 s | exp-91: 3/3 at 106–208 s |
| go (n=3) | **3/3, credit 2.0/3 (0.67)** | rep1 first try, 376 s. rep2 and rep3 scored coverage 0.92 on the first attempt (one spec requirement missed, as in exp-91's go rep1) and passed on the second. rep2's wall-clock is void (#69) |
| typescript (n=3, clean batch) | **0/3, GENUINE** | two runs tested with hand-written `ts-node` scripts that no recognised runner parses (one also had 2 real failures on re-test); one declared `jest` as its test script without depending on it |

**Not featured.** Go is a repeatable one-requirement near-miss. TypeScript under Hermes v0.23.0 fails on
test-harness choices, not on the API code. exp-91's 2/3 ran on Hermes v0.22.2 with a different Node, so the
drop cannot be pinned on the model.

**It took three typescript batches and four harness fixes to get one clean measurement.** This is the
experiment's real finding.
1. **#69:** `hermes gateway stop` refuses without `--yes` while the just-finished turn is listed live (5 of 6
   stops failed). Killing a timed-out run kills only the client, so the turn ran on in the gateway for 66
   min, through the next run. Fixed: `--yes`, and the gateway is stopped on the kill path too.
2. **#70:** `/usr/local/bin/python3` hung at startup. A stale `.pth` pointed into a `~/Documents` that macOS
   was blocking. node-gyp runs it, so every native `npm install` hung, and typescript took 35–60 min instead
   of 3–9. llama-server was busy only ~2,600 s of a ~3 h grid. Fixed on the host (the `.pth` was deleted);
   retort now probes every `python3` on the agent's PATH before each run and fails fast as HARNESS.
3. **#71:** Hermes v0.23.0 builds its terminal env from a login-shell snapshot, so the agent got
   `/usr/local/bin/node` (Node 22) while the scorer runs Homebrew's Node 26. The agent's better-sqlite3 build
   passed 13/13 in its own terminal, but the scorer could neither load nor rebuild it, giving three
   "tests did not run" zeros that `retort diagnose` misread as GENUINE. On re-test under Node 22 all three
   archives pass. Fixed: retort writes its PATH to a file Hermes sources (`terminal.shell_init_files`),
   checked with a probe (the agent now resolves Node 26.7.0).
4. `recover`'s re-evaluate preflight could not find the `evaluate-run` skill when given a relative
   `--experiment-dir`. Fixed by resolving the path first.

Archive: `smoke-crash-67/`, `grid-crash-68/` (crashes), `rest-api-crud/` (go valid; typescript void, #70),
`ts-node-mismatch-71/` (void, #71), `rest-api-crud-ts/` (the clean typescript batch).


## exp-97 — Fable 5.2 on the hard task, 13 languages at low  — COMPLETE, 2026-11-14

**Design:** `claude-fable-5-2 × effort=low × prompt=neutral × language{13} × brazil-soccer-mcp`, n=1,
copied cell for cell from exp-79 (Opus 5.5, low, isolated). Claude Code 2.1.325 (smoke: id accepted,
`--effort` reaches the model, 4 vs 414 output tokens low vs max). 21:07 → 00:29, one run at a time.

**Hypothesis (recorded before the run):** 13/13 at ~\$3–5 a cell, ~\$40–70 total, no undercut of Opus 5.5.
**Result: confirmed, at the top of the cost range.** 13/13, every run on the first attempt, coverage 1.00
everywhere. \$70.59 total, mean \$5.43 and 761 s a run (Opus 5.5 exp-79: \$2.86, 711 s).

| language | Fable 5.2 cost | time | Opus 5.5 (exp-79) | ratio |
|---|---:|---:|---:|---:|
| python | $4.10 | 511 s | $2.31 | 1.78× |
| typescript | $4.42 | 559 s | $2.64 | 1.67× |
| cpp | $4.83 | 639 s | $3.66 | 1.32× |
| objc | $5.00 | 640 s | $3.21 | 1.56× |
| java | $5.19 | 650 s | $2.29 | 2.27× |
| go | $5.32 | 669 s | $3.39 | 1.57× |
| clojure | $5.54 | 698 s | $2.62 | 2.12× |
| rust | $5.57 | 808 s | $2.35 | 2.37× |
| elixir | $5.64 | 783 s | $2.25 | 2.51× |
| csharp | $5.77 | 746 s | $3.40 | 1.70× |
| c | $6.10 | 808 s | $3.72 | 1.64× |
| swift | $6.24 | 986 s | $2.35 | 2.65× |
| erlang | $6.88 | 1388 s | $3.04 | 2.27× |

- **Not featured.** Fable 5.2 now has the full 13×2 grid at 26/26, but Opus 5.5 clears every hard cell
  for less (1.3–2.7× against the isolated exp-79; 2.0–4.7× against exp-75), and Haiku 5.5 / the GPT Terras
  are cheaper on routine. A dominated stack is not added.
- **Tokens are about the same** (1.79M vs 1.70M a run, 17.9 vs 20.8 turns): the higher bill is the per-token
  price, not extra work.
- **About half Fable 5's \$10.47 hard cost**, but Fable 5 ran at default effort, so most of that is the dial.
- Fable 5 keeps its featured slot as the better-replicated (n=21) hard-task alternative; 5.2 is n=1 a cell.
- No harness problems: recover found nothing to re-score.

## 0. exp-98 — GPT-6.2 Sol and GPT-6.2 Astra, 13 languages × both tasks at low  — COMPLETE, 2026-11-22

**Intent:** screen both OpenAI point releases (2026-11-17) on the full 13×2 grid at `low`, n=1, via Codex
0.171.0 with a clean per-run `CODEX_HOME`. Three phases run one at a time by a driver that never starts a
phase that would cross the ~08:06 daily scan: rest-api-crud (both models, 26 runs), brazil Sol (13), brazil
Astra (13). Comparators from master.db: `gpt-6-astra` low (exp-72/73: routine \$0.69, brazil \$2.25, 1.00),
`gpt-6.1-terra` low (exp-92/93). Sol has never been measured here.

**Smoke (2026-11-22):** both ids resolve; effort reaches the model (reasoning tokens Sol 30→157, Astra 10→55
low→high, same correct answer); usage incl. cached input is reported. `pricing.py` had no row for either
(a run would have reported \$0) — added from OpenAI's model pages: Sol \$2/\$0.10/\$10, Astra \$8/\$0.40/\$40.

**Hypothesis, recorded before the run:** both pass ~all 26 cells (routine and brazil are saturated for
frontier models). Astra 6.2 is cheaper per run than 6 Astra (20% lower list, 60% lower cached input). Sol
lands between Terra 6.1 and Astra on cost. Neither undercuts Haiku 5.5 / Terra 6.1 on routine, so the
interesting cells are brazil cost vs Haiku 5.5 (\$0.33) and Opus 5.5 — and any language below 1.00.

**Run:** 10:27 → 21:04, one phase at a time. The ChatGPT-plan Codex quota ran out twice (brazil-sol at
cell 9, brazil-astra at cell 1 and again at cell 10); retort stopped cleanly each time, left the interrupted
cell unrecorded, and `--resume` continued after the reset (15:30, 20:35). Total \$22.94.

**Result: hypothesis mostly confirmed — 25/26 each, and Astra 6.2 far cheaper than 6 Astra — but Sol was
not dominated.**

| language | Sol routine | Astra routine | Sol brazil | time | Astra brazil | time |
|---|---:|---:|---:|---:|---:|---:|
| c | $0.14 | $0.39 | $0.52 | 604 s | $0.71 | 229 s |
| clojure | $0.11 | $0.30 | $0.39 | 369 s | $0.92 | 221 s |
| cpp | $0.16 | $0.34 | $0.52 | 522 s | $0.72 | 240 s |
| csharp | $0.15 ² | $0.54 | **FAIL** | — | **FAIL** | — |
| elixir | $0.16 | $0.32 | $0.47 | 528 s | $0.90 | 321 s |
| erlang | $0.12 | $0.35 | $0.56 | 712 s | $1.26 | 353 s |
| go | $0.11 | $0.27 | $0.64 | 588 s | $0.75 | 214 s |
| java | $0.15 | $0.35 | $0.52 | 525 s | $1.03 | 325 s |
| objc | $0.11 | $0.26 | $0.46 | 528 s | $0.68 | 233 s |
| python | $0.08 | $0.17 | $0.36 | 380 s | $0.70 | 217 s |
| rust | $0.10 | $0.25 | $0.46 | 481 s | $0.73 | 230 s |
| swift | $0.14 | $0.22 ² | $0.73 | 714 s | $0.71 | 223 s |
| typescript | $0.16 | $0.34 | $0.50 | 541 s | $0.94 | 251 s |

² passed on the second attempt (half credit).

- **Both brazil C# misses are the same model choice:** hand-rolled tests inside the app behind `--test`, no
  xUnit/NUnit/MSTest, so `dotnet test` has nothing to instrument (coverage 0, R12 unmet). Sol even hooked
  its checker into `BeforeTargets="VSTest"`. `retort diagnose` mislabelled both TOOLING and `rescore` could
  not recover them — filed #74. Scored as genuine failures.
- **Sol FEATURED for two hard cells** (`FEATURED_STACKS`, n=1, the GPT-6.1 Terra precedent): cheapest 1.00
  in brazil **c** (\$0.52 vs Opus 5.5's \$3.00; Haiku 5.5 is 0.67 there) and **elixir** (\$0.47 vs Haiku's
  \$0.71). Elsewhere it costs more than Haiku 5.5 / Terra 6.1.
- **Astra not featured, but the fastest hard-task mean measured** at ≥0.9 across 13 languages: 255 s
  (Opus 5.5 low pooled 448 s, Haiku 5.5 472 s). On all 16 cells shared with isolated Opus 5.5 low (exp-79,
  exp-83) it was faster and cheaper: 1.1–4.1× on time, 1.3–5.2× on cost. Below 1.00 because of C#; Sol and
  Haiku are cheaper in every hard cell.
- **6.2 Astra vs isolated 6 Astra (exp-82), six matched cells:** 2.2–3.3× cheaper, 1.6–2.6× faster, 18–47%
  fewer tokens — on a 20% list-price cut. The opposite of Fable 5.2's per-token cut that became 2–17%.
- **Also fixed while writing up:** optimal-blog had GPT-5.6 Terra "kept for c on the hard task" — it scores
  0.75/0.00 there; it actually keeps go-hard and csharp-routine.

## exp-99 — metaharness as the ROUTING AGENT, both tasks × 13 languages  — COMPLETE, 2026-12-04

**Intent.** Use metaharness for what it is actually for: choosing the cheapest stack that will
pass, per cell. `retort metaharness route` trains **`@metaharness/router` 0.4.1** (ruvnet's k-NN
cost-optimal router, pinned via `packages/retort-route/`) on **`optimal.json`**: nothing
measured is hard-wired. Candidates are every (stack, effort) optimal.json routes to; a labelled
example per (candidate, language) has quality = that cell's pass-proportion, or an explicit 0
where the candidate is not listed; cost = mean $/run; embedding = one-hot(language), k=1, bar
1.00. The router's decision (made in Node by the real library) is written as the experiment's
`design.csv` with a receipt (`metaharness-routes.json`, embedded in provenance.json). `retort
run` executes it unchanged. Local Hermes stacks are $0, so they win every cell they qualify for.

**Routes** (from optimal.json generated 2026-12-04T17:47:37Z, 1819 runs):
- rest-api-crud: python/go → Qwen3-Coder-Next 80B local, java → ThinkingCap 27B local, c/objc →
  GPT-6.1 Terra @ low, csharp → GPT-5.6 Terra @ default, the other 7 → Haiku 5.5 @ low.
- brazil: c/elixir → GPT-6.2 Sol @ low, go → GPT-5.6 Terra @ low, the other 10 → Haiku 5.5 @ low.
  No local stack clears the hard task anywhere.
- **Why two Terras (GPT-5.6 and GPT-6.1)?** The router takes optimal.json as-is, and the feed
  still routes two cells to the superseded GPT-5.6 Terra, because the newer model has not been
  shown to pass them. rest-api-crud/csharp: 5.6 Terra @ default 1/1 at $0.26 (n=1), while 6.1
  Terra @ low scored 0.67 there (n=3; two passes were second tries, half credit). brazil/go: 5.6
  Terra @ low 1/1 at $0.39 (n=1), and 6.1 Terra has never been run on brazil. Kept on purpose
  (user, 2026-12-04): routing only to "current" models would be a hand-curated override of the
  measurements, which is exactly what training on optimal.json is meant to remove. The write-up
  must explain this.

**Comparison (user, 2026-12-04).** For each benchmark, the cost to run all 13 languages
**on a default frontier model** (existing master.db results: Opus 5.5, Fable 5.2, GPT-6.2 Astra
and Sol, Haiku 5.5 …) **against the metaharness-routed cost**, with pass-proportion and
wall-clock beside it. Generated by `retort report metaharness`, not hand-written.

**Hypotheses, stated up front.**
1. The routed stack reproduces its training pass-proportion (≥12/13 per task). A cell that
   fails is regression to the mean on an n=1 or n=3 training cell, and is reported per cell.
2. Routed cost per benchmark is below every single fixed frontier stack that covers all 13
   languages. The saving over Haiku 5.5 @ low (already the cheapest broad stack) is expected to
   be small in dollars. The large saving is against the "default" frontier choice (Opus/Fable).
3. **Wall-clock gets worse on rest-api-crud.** The $0 local cells take 5–40 min against
   ~1–2 min for Haiku. The router minimises dollars only; that trade-off is the finding to report,
   not hide.

**Design.** n=1 screen per task (13 + 13 runs), one task at a time via a driver script;
deepen only cells that fail or look contested. Versions: Claude Code 2.1.330, codex-cli
0.172.0, Hermes v0.23.0, oMLX on port 8081 (8080 is WirePod, #66). Judge: opus-4.8 (pinned).
Smoke 2026-12-04: m80 loads through retort's stack manager on 8081; Hermes points at 8081 with
context 262144 / max_turns 400; oMLX sampling took the preset (0.7/0.95/40/1.0) and the model
answers. gpt-5.6-terra (default), gpt-6.1-terra (low), haiku-5-5 and gpt-6.2-sol (low) all answer.

**RESULT (2026-12-04): 26/26 passed, every run on the first attempt.** Hypothesis 1 held, 2 held
against every fixed stack that clears all 13 languages, and 3 held: wall-clock is the price.

| benchmark | routed (measured, n=1/lang) | router's predicted cost | Haiku 5.5 low | Opus 5.5 low | Fable 5.2 low |
|---|---|---|---|---|---|
| rest-api-crud | **13/13, \$0.72, 67 min** | \$0.49 | 12/13, \$0.32, 26 min | 13/13, \$6.26, 22 min | 13/13, \$12.17 |
| brazil | **13/13, \$4.83, 106 min** | \$4.15 | 12/13, \$4.28, 102 min | 13/13, \$29.66, 112 min | 13/13, \$70.59 |

(Fixed stacks: sum over languages of master.db mean cost/run, exp-99 rows excluded; live table is
`GEN:metaharness-cost` in optimal-blog.md.)

- **Cost:** 1/9 (routine) and 1/6 (hard) of Opus 5.5 low, the cheapest fixed stack that passes all 13;
  1/17 and 1/15 of Fable 5.2. Haiku 5.5 low is cheaper but misses routine csharp (0.83) and hard c
  (0.67); the routed stack pays ~\$0.40 / \$0.55 more to cover exactly those cells.
- **Without the csharp outlier (user, 2026-12-04):** csharp cost \$0.49 of the routed routine \$0.72
  (GPT-5.6 Terra `default`, the only stack at 1.00 there). Over the other 12 languages the routed
  stack is the CHEAPEST that passes all of them: \$0.23 for 12/12 vs Haiku 5.5 low \$0.31 (12/12),
  Sol low \$1.52, Opus 5.5 low \$5.87, Fable 5.2 low \$11.42; time 60 min vs Haiku's 25. Rendered as
  the third `GEN:metaharness-cost` table (`EXCLUSIONS` in metaharness_cost.py).
- **Time:** the three \$0 local routine cells took 43.6 of 67 min (go 11.6 on the 80B, 60 turns; python
  4.3; java 27.7 on ThinkingCap). The router optimises dollars only.
- **Predicted vs measured cost:** +\$0.23 routine, mostly csharp on GPT-5.6 Terra (\$0.49 vs its n=1
  \$0.26); +\$0.69 hard, mostly Haiku erlang (24.5 min, 10.5M tokens, \$0.93 vs n=3 mean \$0.54).
- **Closed loop:** after `aggregate`, the regenerated optimal.json moved two routes: routine objc
  Terra 6.1 → Haiku 5.5 (Terra's new run was dearer), hard erlang Haiku 5.5 → GPT-6.2 Sol low on n=1
  (Haiku's expensive run raised its mean) — the documented n=1-wins-on-noise weakness, now live. The
  featured 80B stack counts only exp-38/39 rows, so exp-99's two 80B passes do not raise its n;
  ThinkingCap's java pass does (n=4).
- **No harness surprises:** `retort recover` found nothing to fix in either half; no second-try passes.

**Run notes (recorded because they touch timing):**
- The first driver died with the Claude session at cell 4 (csharp, mid-run). `--resume` re-ran that
  cell from scratch; cells 1–3 kept. The relaunched driver was detached (`nohup`) under
  ~/.retort/drivers/.
- **oMLX orphan:** the stack manager's oMLX server (port 8081) outlived the rest-api-crud `retort run`,
  orphaned to init holding 23 GB, and was still resident for ~1 min of brazil's first cell (c, Sol) before
  being killed by hand. Wall-clock of that one cell may be slightly affected; turns/tokens/cost are not.
  **To fix:** the stack manager should stop the server it launched when `retort run` exits.
- `retort monitor` printed per-cell `$tot` to one decimal (codex/Haiku cells read "\$0.0"); stored costs
  were correct. Fixed to two decimals.
- All 8 blogs reviewed: optimal (new section + GEN:metaharness-cost), harness (status was "no consumer";
  also a stale "Opus 4.8 is the cloud path" line), model (board regenerated, what's-new), tasks
  (cheapest-per-language table rebuilt: objc routine and erlang hard changed hands), experiments (counts,
  Routing category). levels/versions/prompt: nothing exp-99 touches.

## exp-100 — Qwen4-35B-A3B, the next generation of our incumbent local model  — COMPLETE, 2026-12-06

**Intent.** Qwen4-35B-A3B (Alibaba, weights 2026-12-03/04; scan entry 2026-12-04) is the
same-size successor to the Qwen3.6-35B-A3B in the featured local stack, claiming DeepSWE 61.8 (best
local candidate on the list). If it clears more languages at 1.00, it adds \$0 routes to optimal.json,
and the metaharness router (exp-99) will send more cells to local automatically.

**Design (user, 2026-12-04: "run Qwen4; if it looks good on the common languages, try the full set").**
- **Phase A, common languages:** rest-api-crud × {python, go, typescript}, n=1 screen (a new model),
  **Qwen4-35B-A3B** and a **Qwen3.6-35B-A3B control on the same new oMLX**. The control exists
  because Qwen4 needs oMLX **0.8.5** (installed: 0.5.0rc1; 0.8.5 added `qwen4_moe` on 2026-12-04),
  and the 35B's master.db numbers were measured on the old one. Without it, a difference would mix
  the model with the serving layer.
- **Phase B, only if Qwen4 passes ≥2 of 3 in Phase A:** all 13 languages, n=1. Deepen to n=3 only
  cells that pass, or that flip the routing.
- Stack: oMLX 0.8.5, `mlx-community/Qwen4-35B-A3B-4bit-text` (31.3 GB; the text-only build; the
  `oQ4e` requant class is avoided after the Muse Glimmer false zero), Hermes v0.23.0, port 8081
  (8080 is WirePod), context 262144, `context_threshold` 0.9, **sampling held at the incumbent's
  0.6 / 0.95 / 20 / rep 1.0** for a matched comparison. Qwen's own thinking recommendation
  (temp 1.0, presence_penalty 1.5 when not thinking) is the trap CLAUDE.md records. Thinking: on, the
  model default; record it.

**Hypothesis.** Qwen4 ≥ the 35B control on all three common languages, and it clears at least one
language the incumbent local stacks do not (none clears typescript unattended today: 80B 0.83).

**Smoke before the grid (CLAUDE.md):** load on oMLX 0.8.5; a real `<tool_call>` round trip through
Hermes; `_effective_stack.json` shows ctx 262144 / threshold 0.9 / the preset sampling; oMLX
settings.json carries the sampling and the server honours it; the playpen write works; the
oMLX server is gone after `retort run` exits (the 2026-12-04 shutdown fix).

**Phase A result (2026-12-04 17:55):** Qwen4 python 1.00 (11.2 min), go 1.00 (10.9), typescript
crash (a repetition loop after 15 min fighting `tsc` — `moduleResolution=node10` removed in current
TypeScript; Hermes' repetition guard ended the session; `retort diagnose`: GENUINE). Control (35B, same
oMLX 0.8.5): python 1.00 (3.0 min), go 1.00 (4.2), **typescript 1.00 (3.5)** — a language no local stack
had cleared unattended. Gate met (2/3) → **Phase B: all 13 languages, BOTH stacks** (the control is
extended because the new serving stack may be lifting the 35B on its own). The crashed ts cell is
retried under `--resume` per the harness rule (crashes always re-run).
**Smoke findings (fixed before Phase A):** oMLX 0.8.5 resolves sampling request > per-model >
global and seeds per-model records from each model's generation_config (temp 1.0 for Qwen4,
ThinkingCap, the 80B), so retort's global sampling was silently ignored. The stack manager now pins
the preset on the model record and refuses to run if it does not match after restart; verified
temp 0 → 3/3 identical outputs, 0.6 → 3/3 distinct.

**Phase B @ 0.6 (ran to completion overnight; the stop request was lost with the session):** Qwen4
3/13 (python, go, java); **all 11 Qwen4 failures were Hermes' repetition guard cutting a loop**
(`retort recover`: 15 GENUINE, 0 TOOLING). Control (35B, oMLX 0.8.5): c*, clojure, java, objc*, rust,
typescript pass (* = second try, half credit); cpp/swift looped late (140–165 calls); csharp, elixir,
erlang fail.
**Temp-1 arm (`rest-api-crud-temp1`, Qwen's own thinking sampling), stopped after 3 cells:** python 1.00
(3.4 min), go 1.00 (26.6 min), typescript looped again (44 calls, 57 min).
**THE LOOPS ARE THE SERVING LAYER'S, not (only) the model's:** ~330 earlier local Hermes runs in the
archive (exp-31…exp-99, old oMLX and llama.cpp, incl. exp-96/99 on the SAME Hermes v0.23.0) had **zero**
repetition-guard failures; on oMLX 0.8.5 there were 14, including the 35B, which had never looped.
oMLX 0.8.5 also introduced a fused sampler "for every request"; upstream #6044 (2026-12-05) reports
Qwen4/Inkling looping on 0.8.5 (with MTP; MTP is off here). **oMLX 0.8.5 is not fit for measurement
until that is resolved** — revert to 0.5.0rc1 (kept at /Applications/oMLX-0.5.0rc1.app) for any
routing-relevant local run.
**Llama.cpp arm (`rest-api-crud-llamacpp`):** Qwen4 on llama.cpp 1.1.1 (b12977), official ggml-org
Q4_K_M (rev d41263c), Qwen's thinking sampling (1.0/0.95/20, min_p 0 — llama.cpp defaults to 0.05),
all 13 languages n=1. Verified: /props reports the preset; temp-0 request → 1/3 distinct; tool call
parses; 57.7 tok/s (oMLX: 18). Question: does Qwen4 loop off oMLX 0.8.5?

**Llama.cpp arm RESULT (2026-12-05 18:01 → 12-06 00:46): Qwen4 10/13 at 1.00, ALL first attempt, ZERO loops**
— python 4.5 min, go 8.0, typescript 4.7, c 40.9, clojure 38.3, cpp 14.3, csharp 7.9, java 14.9, rust 18.3,
swift 43.6. elixir / erlang / objc hit the **60-min hard wall** (erlang and objc with code_quality 1.00 and
test_coverage 1.00 — working code, not yet declared done). So the oMLX 0.8.5 loops were the serving layer's.
Re-run of the three walled cells at **timeout 120** (`rest-api-crud-llamacpp-wall120`) in progress.
**A second unrecorded parameter, found on the way:** Hermes `agent.verify_on_stop` was **ON** in
~/.hermes/config.yaml (Hermes' default is OFF; most likely left by exp-62's verify-on preset), and retort's
`_effective_stack.json` read it at the wrong nesting level, recording `null` for every local run since
exp-62. With it on, Hermes writes a protected `.hermes/environment.json`; Qwen4 tried to edit it, Hermes
demanded human approval and the one-shot detached ("Input required"). The llama.cpp arm pins it OFF (the
first attempt with it on is kept in `smoke-llamacpp-verifyon-aborted/`), and `_effective_stack.json` now
records `hermes_effective` from the right keys. Local runs that ran with it ON (unrecorded): at least
exp-99's local cells and exp-100's oMLX arms; possibly every local run since exp-62 (exp-64…exp-96).

**Was blocked on (2026-12-04):** disk. 20 GB free; local Time Machine snapshots pin ~230 GB of deleted
files until the external backup completes. Also the oMLX 0.8.5 install, the user's app.

**RESULT (2026-12-06). Qwen4-35B-A3B on llama.cpp is the first local stack to clear every routine language,
and the first to pass the hard task. On oMLX 0.8.5 it looped. The serving layer was the variable.**

| arm (all Hermes v0.23.0) | engine / sampling | result |
|---|---|---|
| Phase A+B (`rest-api-crud/`) | oMLX 0.8.5, temp 0.6 | Qwen4 3/13 (py, go, java); **11/11 failures = repetition loops** |
| control (`rest-api-crud/`) | oMLX 0.8.5, 35B, temp 0.6 | 4/13 first-try (py, go, java, **ts**) + c, objc on 2nd try; cpp/swift loop late |
| temp-1 (`rest-api-crud-temp1/`) | oMLX 0.8.5, temp 1.0 | py, go pass; ts loops again (stopped after 3) |
| **llama.cpp** (`-llamacpp/`, `-wall120/`) | llama.cpp 1.1.1, temp 1.0, verify_on_stop off | **13/13 first try** (elixir/erlang/objc needed the 120-min wall) |
| deepen (`-llamacpp-deepen/`) | same | ts, csharp, cpp, objc **3/3**; rust **2/3** (one loop) |
| **hard task** (`brazil-llamacpp/`) | same | **python, go, typescript 3/3** (30, 33, 67 min) |

- **Loops are mostly the serving layer:** ~330 earlier local Hermes runs, 0 loops. On oMLX 0.8.5, 14 loops in
  ~33 runs, including the 35B, which had never looped. On llama.cpp, 1 loop in ~29 Qwen4 runs (rust). oMLX 0.8.5
  also shipped a new always-on fused sampler. Upstream #6044 reports Qwen4/Inkling loops on 0.8.5 (with MTP).
  Installed oMLX reverted to 0.5.0rc1 (0.8.5 kept at /Applications/oMLX-0.8.5.app).
- **Slow:** 4–8 min on python/go/ts/csharp, 14–27 on cpp/java/rust/objc, 38–77 on c/clojure/swift/elixir/
  erlang. A 60-min wall binds; the featured stack excludes the three wall-truncated runs (CLAUDE.md: a cap
  that binds measures the cap).
- **Featured** as "Qwen4-35B-A3B (local llama.cpp, $0)". optimal.json now has a $0 local route in 12/13
  routine languages (rust back to cloud at 2/3) and, for the first time, in hard python/go/typescript.

**Found and fixed along the way:**
1. oMLX 0.8.5 resolves sampling request > per-model > global and seeds per-model records from each model's
   generation_config (temp 1.0). retort's global settings were silently overridden. The stack manager
   now pins the preset on the model record and refuses to run on a mismatch (temp-0 probe: 3/3 identical).
2. Hermes `agent.verify_on_stop` was ON (its default is off), probably since exp-62's verify-on preset.
   `_effective_stack.json` read it at the wrong nesting and recorded null for every local run since.
   With it on, Hermes writes a protected `.hermes/environment.json`. Qwen4 tried to edit it, Hermes asked
   for human approval, and the one-shot run detached. Now recorded as `hermes_effective` and pinned off
   per preset. **Unrecorded exposure:** local runs from ~exp-62 to exp-100 may have run with it on.
3. The stack manager now stops the server it launched (atexit + SIGTERM). A detached run inherits SIGINT
   as ignored, so SIGTERM is the only stop.
4. Multi-backend stack registries (`serving.backend: multi`), so one routed experiment can span oMLX and
   llama.cpp (exp-101).

## exp-101 — metaharness routing, second turn of the loop (local routes everywhere)  — COMPLETE, 2026-12-06

**Intent.** exp-100 put a \$0 local route in every routine language (Qwen4-35B-A3B on llama.cpp in 10,
the 80B / ThinkingCap on oMLX in python/go/java). Re-run exp-99's routine half through
`retort metaharness route` on the regenerated optimal.json and measure what the loop delivers:
cost should fall from exp-99's \$0.72 to \$0, and wall-clock should rise (Qwen4 takes 40–80 min on
c/clojure/swift/elixir/erlang). That trade, and the pass-proportion it holds, is the result.
**Needs:** the multi-backend stack manager (`serving.backend: multi`, 2026-12-06) — the routes span
llama.cpp and oMLX 0.5.0rc1 in one experiment; timeout 120 (Qwen4's niche languages bind at 60).
**Wait for:** exp-100's deepen batch, which may move routes (n=1 → n=3).

**RESULT (2026-12-06 09:30 → 22:46):** routes from optimal.json of 2026-12-06T17:14Z (1903 runs). Routine:
12 local (Qwen4/llama.cpp ×9, 80B ×2, ThinkingCap ×1) + rust → Haiku 5.5 low. Hard: Qwen4 local ×3
(py/go/ts), 10 cloud.

| routed | exp-99 (turn 1) | exp-101 (turn 2) |
|---|---|---|
| routine | 13/13, \$0.72, 67 min | **13/13, \$0.016, 361 min** |
| hard | 13/13, \$4.83, 106 min | **12/13, \$4.50, 371 min** |

- **Routine:** every cell passed on the first attempt. Cost 1/45 of turn 1, wall-clock 5.4×. Qwen4 took 9–55
  min (C 45.5, clojure 30.4, cpp 31.9, csharp 9.4, elixir 33.5, erlang 53.5, objc 43.3, swift 40.0, ts 13.8);
  80B go 5.1 / python 3.5; ThinkingCap java 50.0; Haiku rust 1.2 (\$0.016).
- **Hard:** all 10 cloud cells passed. Qwen4: typescript passed (23.7 min), go passed in **110.3 min**
  (exp-100: 33), and **python timed out at the 150-min wall** (exp-100: 29.9). Saved \$0.33 at 3.5× the
  wall-clock and lost a language. The router trusted three one-run \$0 routes on a slow, variable
  stack. That is the n-blindness noted in docs/metaharness.md, now costly. Brazil python is back to cloud
  in the regenerated feed (1/2).
- **Harness:** the multi-backend registry switched llama.cpp ↔ oMLX 0.5.0rc1 cleanly mid-run (one
  server resident at a time). verify_on_stop recorded OFF in every local cell (`hermes_effective`).
  `retort recover`: 0 TOOLING.
- **Blogs reviewed (all 9):** optimal (Qwen4 config, oMLX 0.8.5 forbidden, temperature rule qualified,
  both turns), metaharness (second-turn section, what's next), model (what's new, two dated
  supersede/qualify notes), harness (engine section, featured stacks, metaharness status), tasks
  (first local hard-task pass, cheapest table refreshed), experiments (counts, categories, two harness
  rows). levels / versions / prompt: nothing these experiments assert against.

## exp-102 — metaharness routing with an evidence + time budget  — COMPLETE, 2026-12-07

**Intent.** exp-101 showed a cost-only router trading hours for cents and trusting one-run \$0 routes.
retort-route now has opt-in filters: `min_n` (a candidate needs ≥ N runs in the cell) and `max_minutes`
(mean cell wall-clock ≤ M), and optimal.json lists every qualifying candidate per cell. Route the
routine benchmark with min_n 2 + max_minutes 30 and measure it. **Prediction (offline replay):** 6 local
+ 7 Haiku cells, about \$0.21 and 102 min, against exp-101's \$0.02 / 361 min and exp-99's \$0.72 / 67 min.
**Hypothesis:** 13/13 holds, and the wall-clock lands near the prediction (the budget uses cell means,
so slow outliers can still overshoot). Also checks that the tie-break flaw is avoided: equal-cost \$0
candidates were picked by list order, ignoring n. min_n is the guard.

**RESULT (2026-12-06 23:27 → 2026-12-07 01:42): 13/13, all first attempt, \$0.25, 131 min.** Routes: Qwen4 local
cpp / csharp / objc / typescript, 80B go / python, Haiku 5.5 low for c, clojure, elixir, erlang, java, rust,
swift (ThinkingCap java dropped: mean 37 min > 30; Qwen4's one-run python/go/java dropped by min_n).
Against the prediction (\$0.21 / 102 min): cost on target, wall-clock +29%. Qwen4 cpp took 34.0 min and objc
32.5 against cell means of 23.6 and 28.5. A budget on means cannot cap one run. The \$0 tie-break flaw
is fixed by min_n in practice, but it is still structural: Router breaks equal-cost ties by list order.
`retort recover`: nothing to fix. Blogs reviewed: metaharness (third run + table), optimal (budgeted routing +
recommended setting), harness, model, experiments (counts, Routing row), tasks (four cheapest-table rows
drifted, refreshed). levels / versions / prompt unaffected.

## exp-103 — does MTP speculative decoding make Qwen4 fast enough for the time budget?  — COMPLETE, 2026-12-07

**Intent.** exp-102 showed the router's remaining cost is wall-clock: Qwen4 takes 30–80 min on c, clojure,
swift, elixir and erlang, so a 30-min budget sends them to cloud. Its official GGUF ships an MTP sidecar
for llama.cpp's `--spec-type draft-mtp`. **Smoke (2026-12-07):** decode about 1.2× faster (greedy 56.7 → 69.7
tok/s; sampled 1.0–1.4×; 38–60% of drafts accepted); no runaway loops in 12 generations; greedy output
deterministic across restarts both ways, but NOT identical to plain decoding. So MTP changes the
numerics and must be measured as its own stack (served as `Qwen4-35B-A3B-mtp`, never pooled with the
featured one).
**Design:** c, clojure, swift, elixir, erlang, typescript; n=1; 120-min wall; otherwise exp-100's featured
config. Comparators: the same stack without MTP (2–4 runs per language).
**Hypothesis:** pass rate unchanged, wall-clock down 10–20% (decode is only part of an agent's time).
Not enough to bring the 40–55-min languages under 30 min, but possibly cpp/objc (24–28 min means).

**RESULT (2026-12-07 01:58 → 04:31): 6/6 pass, all first attempt; the five slow languages ran in 0.57× the time.**
MTP was live throughout: the server loaded the sidecar, and 47% of 558K drafted tokens were accepted.

| language | MTP min (n=1) | plain min (mean, n=2) | MTP turns | plain turns | MTP Mtok | plain Mtok |
|---|---|---|---|---|---|---|
| c | 27.5 | 43.2 | 61 | 43 | 5.5 | 4.4 |
| clojure | 17.0 | 34.4 | 41 | 58 | 2.7 | 4.8 |
| swift | 25.2 | 41.8 | 30 | 59 | 2.5 | 5.3 |
| elixir | 24.2 | 40.9 | 56 | 53 | 4.9 | 6.0 |
| erlang | 34.3 | 65.5 | 90 | 157 | 10.0 | 19.4 |
| typescript | 9.8 | 9.9 (n=5) | 15 | 18 | 0.6 | 0.7 |

**Two effects, about half each.** Over the five slow languages MTP took 128 min against 226, and 278 turns
against 370. Per turn it was 0.76× the time (about 1.3× faster, in line with the smoke's decode gain).
The rest is fewer turns. That part is n=1 run-to-run variance, and the next runs may not repeat it.
TypeScript is short and prompt-bound, and it gained nothing.
**Hypothesis:** pass rate held. Wall-clock fell far more than the predicted 10–20%. Four of the five slow
languages came in under 30 min (erlang 34). If that survives deepening, a 30-min budget could route them locally for \$0.
**Not yet featured.** n=1, and MTP changes the numerics. It stays a separate stack
(`llamacpp/Qwen4-35B-A3B-mtp`) until it has n ≥ 2 per cell. Next: deepen those five languages to n=2, then
re-run exp-102's budgeted routing with MTP in the feed.
`retort recover`: nothing to fix. Blogs reviewed: optimal (Qwen4 config: MTP option), experiments (Local
models row), harness, metaharness (what's next), model. levels / versions / prompt / tasks unaffected.

**DEEPEN (2026-12-07 04:43 → 08:29): +1 MTP run on each of the five slow languages (→ n=2).** c, clojure, swift and
elixir passed again, in 23.4, 29.6, 22.9 and 17.9 min. Erlang hit the 120-min wall after context grew to
~210K and compacted several times; draft acceptance stayed at 47%, so this was not a repetition loop, and
`retort diagnose` called it GENUINE. Plain Qwen4 also failed one of its three erlang runs. n=2 means: c 25.4 (plain 43.2),
clojure 23.3 (34.4), swift 24.1 (41.8), elixir 21.0 (47.3); turns 159 against 213 over those four. So the
speedup held at 0.56× (hypothesis: ~0.7×), about 1.3× per turn plus fewer turns. **Erlang MTP: 1/2.**
The erlang cell ran 06:28–08:28 and overlapped the daily scan (~08:05). Its wall-clock is the cap, so
nothing measured was affected. **Featured** as "Qwen4-35B-A3B + MTP (local llama.cpp, \$0)". It is listed
after the plain stack, so at equal \$0 the plain stack still wins unless a time budget rules it out.
Also fixed: provenance never recorded llama-server's flags (exp-103's MTP was visible only in stacks.yaml
and the server log). Each run's `_effective_stack.json` now carries `server_launch_cmds`, and presets can
carry their own `serve_flags`.

## exp-104 — metaharness routing with the time budget, now that Qwen4 + MTP is in the feed  — COMPLETE, 2026-12-07

**Intent.** exp-102 (min_n 2, max_minutes 30) sent c, clojure, elixir and swift to Haiku because plain Qwen4
took 34–47 min there. With MTP (exp-103, n=2) they average 21–25 min, so the same budget now routes them to
the free MTP stack. **Design:** `retort metaharness route --min-n 2 --max-minutes 30` on optimal.json
2026-12-07 → 10 local cells (4 Qwen4+MTP, 4 Qwen4, 2 80B) + 3 Haiku 5.5 low (erlang, java, rust). One
multi-backend stacks.yaml serves q4cpp and q4mtp from one llama.cpp backend, using the new per-preset
`serve_flags`; each run records the server's actual command line (`server_launch_cmds`). n=1 per language.
**Prediction (offline replay):** \$0.08 and ~189 min, against exp-102's \$0.25 / 131 min. The budget
caps each cell, not the total.
**Hypothesis:** 13/13; cost ≈ \$0.08; wall-clock within ±30% of 189 min.

**RESULT (2026-12-07 08:36 → 12:39): 13/13, all first attempt, \$0.082, 207 min.** The four MTP cells took c 29.3,
clojure 24.5, elixir 13.8 and swift 18.1 min. Plain Qwen4 took cpp 27.6, csharp 47.5, objc 15.6 and typescript 10.9; the 80B took go 5.4 and
python 6.2; Haiku took erlang 4.7, java 1.7 and rust 1.1. Against the prediction (\$0.08 / 189 min), cost was on target and wall-clock +9%,
almost all from csharp: 47.5 min against a cell mean of 17.3. As in exp-102, a budget on means cannot cap one run.
Against exp-102 it is a third of the dollars at 1.6× the time. Both meet the per-cell budget; this one keeps
more cells free. `server_launch_cmds` verified per run: MTP flags present on exactly the four q4mtp cells.
The runner grouped cells by stack, so llama.cpp was restarted only twice.
`retort recover`: nothing to fix. Blogs reviewed: metaharness (fourth run + trade table + what's next), optimal
(budgeted-routing paragraph; GEN tables), harness (routing status), experiments (Routing row), model (GEN).
levels / versions / prompt / tasks unaffected.

## exp-105 — the hard task through metaharness, with Qwen4 + MTP as a free candidate  — COMPLETE, 2026-12-08

**Intent.** On the routine benchmark the loop went \$0.72 → \$0.08 (exp-99 → exp-104). The hard benchmark (brazil-soccer-mcp)
has only had exp-99 (\$4.83, all cloud) and exp-101. In exp-101, the router trusted three one-run \$0 Qwen4 routes and lost python
to a 150-min timeout. Two stages:
**exp-105a (evidence):** Qwen4 + MTP (q4mtp, as in exp-103/104) on brazil python / go / typescript, n=2, 150-min wall.
These are the languages plain Qwen4 has passed: go 2/2 in 72 min, typescript 2/2 in 46, python 1/2 in 90.
**exp-105b (routed):** regenerate optimal.json, then `retort metaharness route --task brazil-soccer-mcp --min-n 2` plus a time
budget chosen from 105a's means (likely `--max-minutes 60`). One run per language. Compare with exp-99 / exp-101 hard and with
the fixed stacks.
**Hypothesis:** MTP keeps the ~0.6× wall-clock on the hard task: go ~45, ts ~28, py ~55 min. go and ts pass 2/2 and python ≥ 1/2.
The routed hard benchmark is 13/13 for less than exp-99's \$4.83: each local cell saves \$0.2–0.4 of Haiku/Sol spend.

**exp-105a RESULT (2026-12-08): 6/6 pass, but no speedup.** MTP python 57.8 min mean (77.4, 38.3), go 93.1 (81.9, 104.3),
typescript 69.7 (62.1, 77.4). Plain Qwen4: python 90.0 (including a timeout), go 71.6, typescript 45.5. Per-turn time is about
the same (MTP 32–43 s/turn, plain 23–45). On the hard task, turns run at roughly 130K tokens of context, so prompt processing,
not decode, sets the pace, and the turn count varies 57–145 between runs. The ~0.6× from the routine task does not carry over.
MTP's gain here is reliability (6/6 against plain 5/6), and n=2 is too small to separate the two stacks.

**exp-105b routed design (fixed before launch).** `--min-n 2 --max-minutes 90` on optimal.json generated
2026-12-08T08:02:39Z. A 60-min budget would keep only python and typescript local. 90 is chosen so the run tests what the user
asked for, Qwen4 on the hard task. Routes: go and typescript go to plain Qwen4 (2/2 at 72 and 46 min), python to Qwen4 + MTP
(2/2 at 58), c to GPT-6.2 Sol low, and the other nine to Haiku 5.5 low. **Prediction:** 13/13. Router-predicted cost is
9 × \$0.356 + \$0.494 = **\$3.70** (exp-99: \$4.83). Wall-clock is about 175 min local plus about 2 h cloud. The risk is one of the
three local cells running past 150 min, as python did in exp-101.

**exp-105b RESULT (2026-12-08 00:04 → 09:44, paused 05:21–08:20 for the daily scan): 12/13, \$4.23, 356 min.**
c (Sol) 8.3 min; Haiku cells 6.0–14.9 min, \$0.20–0.77 each. Local cells: python (MTP) passed in 71.7 min, go (plain) passed in
108.6 min against a 71.6 mean, and **typescript (plain) failed at 83.3 min**. Over 37 calls, Qwen4's reasoning used up the
output-token limit on every continuation, Hermes printed "No visible answer was produced", and nothing was finished. This is
the first such failure in 92 Qwen4 runs. `retort diagnose`: GENUINE, "no recorded reason". **Fixed afterwards:** diagnose now reads the agent's end-of-session
message and reports "agent stopped on output-token limit ... [37 API calls, 212784 output tokens]". Not re-run, consistent with exp-101's python timeout. Cost against the prediction: \$4.23 vs \$3.70. All of it is the
ten cloud cells, with clojure \$0.77 and objc \$0.63 against about \$0.36 means.
**Verdict:** the hypothesis failed on both counts (12/13, and \$4.23 is barely under exp-99's \$4.83). Fixed Haiku 5.5 low is
12/13 for \$4.28 in 102 min. On the hard task a free cell is worth about \$0.36 and costs an hour or more, with real variance:
plain Qwen4 is now 6/8 hard, and n=2 at bar 1.00 cannot tell 0.75 from 1.00. **Recommendation:** route hard work cloud-only, or
keep `max_minutes: 30`, which does the same.
Also fixed: `metaharness_cost` counted the exp-105a evidence screen (slug `...-screen`) as a routed benchmark row; screens are
now excluded (test added). `retort recover`: nothing to fix. Blogs reviewed: metaharness (summary, fifth run + hard trade
table, what's next), optimal (hard-routing advice, MTP row, Qwen4 hard tally; GEN), harness (MTP hard caveat, routing status,
undiagnosed failure mode), tasks (hard-task local update), experiments (Local models + Routing rows), model (lead, MTP note,
superseded box; GEN). levels / versions / prompt are unaffected: no effort, version or prompt claims moved.


## exp-106 — Opus 5.5 baseline on plausibility-from-docs (a new, unknown codebase)  — COMPLETE, 2026-12-13

> **Relabelled 2026-12-17:** exp-106 to exp-110 ran on the pre-release design docs (plausibility @ `934dd72`, ADRs 1–16, 35 requirements). That task is now bundled, unchanged, as `plausibility-prerelease`, and these experiments' configs, `master.db` and `optimal.json` carry that label. `plausibility-from-docs` now names the v0.1.0 release docs (ADRs 1–21, 43 requirements). Where the entries below say `plausibility-from-docs`, read `plausibility-prerelease`.

**Intent** (planned with exp-107 on 2026-12-13): measure the ceiling rung of a metaharness *ramp* before designing the ramp.
New bundled task `plausibility-from-docs`: rebuild github.com/adrianco/plausibility from its PRFAQ, DESIGN.md and 16 ADRs
only, with the ADR amendments that recorded the reference build's results removed. ADR 3 fixes Rust + Go, so one cell,
`language=rust`. Kani banned in the prompt. 35 pinned requirements in milestone order. Opus 5.5 `low`, Claude Code 2.1.346,
n=1, 240-min cap. **Hypothesis:** no full pass; coverage ~0.5–0.75; the cap may bind.

**Result: FAIL at the spec gate, requirement coverage 0.943 (33/35), \$6.90, 26.8 min agent time, 92 turns.** Much better
than predicted, and nowhere near the cap.
- Attempt 1: 74 turns, 23.2 min, \$6.14, coverage 0.857. It built all four milestone groups: SPEC.md, the deterministic
  simulator and scorer, the Rust core (no dependencies), the Go port, the C ABI, the cold path, the control contract and
  filters, and a static viz page. The Rust and Go hot paths were field-identical on 15 golden scenarios and 8,000 random streams.
- Self-repair attempt 2: 18 turns, 3.6 min, \$0.76. Added the ruVector pin and hazard-4 cross-signal detection; coverage 0.943.
- **Missed:** R34, the Lean model. That was **TOOLING**: the host had no Lean toolchain and the preflight installed none, so
  R34 was unreachable for every stack. The agent said so in SPEC.md §13 and took the golden outputs from the Rust reference
  instead. R27 was partial: a static viz page with no TypeScript SPA and no WebSocket server.

**Three harness defects found, all fixed before exp-107:**
1. **A second-try run recorded only the repair attempt's spend** (#76). retort.db said \$0.76 / 218 s / 18 turns. Fixed in
   `run/attempts.py` (ee3a7ef0). `scripts/backfill_second_try_spend.py` (60e761e5) corrected **166 historical second-try
   runs: +\$115.47 on \$50.28 recorded**. No route changed; 7 routed-cell costs rose.
2. **No Lean.** Tasks can now declare toolchains (`toolchains: [lean]`). The preflight installs elan and configures Lean 4
   stable, because elan's proxies are on PATH but fail until a default toolchain is set (62b06d6c).
3. **`retort recover` flipped this spec-failed run to `completed`.** The rescore step passes on the mechanical scorers, and the
   reevaluate step reproduced 0.9429 but did not flip the status back. Headline numbers were unaffected (a pass is
   `requirement_coverage >= 1.0`), but the status was wrong. Status restored by hand. The ramp's verdict now follows the
   metric, not the status. Also seen: recover's reevaluate ran the judge at the CLI default model, not the pinned `opus-4.8`.
   Same coverage here, but it is the moving-judge risk the pin exists to prevent.

**What it means for exp-107:** the ceiling rung does not fully pass a task this size, even with self-repair. The ramp's bar
stays **full unattended pass** (user decision, 2026-12-14), now with Lean available, so "nothing on the ladder passes" is a
live outcome. Recorded as such before launch.

## exp-107 — metaharness RAMP on a new, unknown codebase (plausibility-from-docs) — DONE 2026-12-14

**Intent.** Every metaharness experiment so far (exp-99, 101, 104, 105) routed from `optimal.json`,
so it needed earlier measurements of the task. The case that matters when onboarding a new codebase
is the cold start: no history at all. The pattern to build tooling for is a **ramp**: start on the
cheapest stack, and when a run fails, rerun on the next stronger one until something works. The
first rung that succeeds is the minimum stack for that work, and the failures below it are the
evidence. It is metaharness's own escalate-the-residual pattern (darwin-mode LEARNINGS.md §5, §25),
built as `retort metaharness ramp`.

**Task.** `plausibility-from-docs`: rebuild github.com/adrianco/plausibility from its PRFAQ,
DESIGN.md and 16 ADRs. One cell, `language=rust` (ADR 3 fixes Rust + Go). Kani banned. **Lean 4
now installed by the preflight** (exp-106 had none, so R34 was unreachable).

**Baseline, exp-106 (past-experiments):** Opus 5.5 `low` reached 0.857 unattended and 0.943 after
self-repair, $6.90 and 26.8 min. It failed the gate on R34 (no Lean) and on R27 partly (no
TypeScript SPA or WebSocket).

**Design.** n=1 per rung, fresh workspace per rung, each rung its own sub-experiment
(`experiments/adrianco/experiment-107-plausibility-ramp/ramp/rung<N>-<model>/`). Ladder, all `low`
except the local rung: Hermes Qwen4-35B-A3B + MTP (local, $0) → GPT-6 Luna (codex) → Haiku 5.5 →
GPT-6.1 Terra (codex) → Sonnet 5.5 → Opus 5.5. Budget per rung as exp-106: 240 min, stall 40,
600 turns.

**Success bar (recorded before launch): FULL UNATTENDED PASS.** That means requirement_coverage ≥ 1.0
with no wrong answers, on the first attempt; a self-repair pass is half credit and does not stop the
ramp (user decision, 2026-12-14). The status alone is not trusted, per exp-106's recover defect.

**Hypothesis.** The local and Luna rungs fail early. Given exp-106, the most likely outcome is that
**no rung passes**: the ceiling scored 0.857 unattended, and Lean adds a requirement no stack has
met yet. A pass on any rung would be the surprise. In that case the ramp still reports each rung's
coverage, cost and time, which is the curve the tooling exists to produce. Expected spend: about
$15–20, mostly the Sonnet and Opus rungs; wall-clock up to about 8 h if the local rung uses its
full cap.

**Result: NOTHING ON THE LADDER PASSED. Total \$11.88 over the six rungs, 263 min of agent time.** The local rung used 184 min of that. The five cloud rungs ran 14:15–17:25. The hypothesis held, but not in the expected shape: coverage did not rise with the ladder. Two rungs reached 34/35, and both missed the same requirement.

| rung | stack | outcome | coverage | cost (both attempts) | agent time |
|---|---|---|---|---|---|
| 0 | Hermes + Qwen4-35B-A3B MTP (local) | **crashed**: context full at 261,711 / 262,144 | — | \$0 | 184 min |
| 1 | GPT-6 Luna `low` (codex) | spec fail | 0.514 (18/35) | \$0.06 | 12.7 min |
| 2 | Haiku 5.5 `low` | spec fail | **0.971 (34/35)** | \$1.57 | 20.4 min |
| 3 | GPT-6.1 Terra `low` (codex) | spec fail, stopped early | 0.457 (16/35) | \$0.12 | 3.3 min |
| 4 | Sonnet 5.5 `low` | spec fail | 0.829 (29/35) | \$2.30 | 13.3 min |
| 5 | Opus 5.5 `low` | spec fail | **0.971 (34/35)** | \$7.83 | 30.1 min |

Every cloud rung needed the self-repair attempt. So none could have counted even at 35/35 on attempt 2: that would have been half credit, which the bar excludes.

- **R29 is the wall.** It requires ruVector, pinned at commit 36563ff, behind the cold path's traits. Haiku and Opus both built the traits and detected hazards 2, 4 and 9 with in-crate implementations, but neither linked ruVector. Haiku's README calls it "not available offline here", yet neither agent attempted a `git` or `cargo` fetch. The PRFAQ links github.com/ruvnet/ruvector, the commit is reachable from the host, nothing in the task discourages network use, and Opus 5.5 did fetch it in exp-106's repair attempt. **GENUINE**: at `low` effort the Claude models prefer a dependency-free local implementation over a pinned git dependency.
- **Lean is no longer the blocker.** With the preflight installing Lean 4, Haiku and Opus both built the executable Lean model (R34) that exp-106 could not. Sonnet's was partial.
- **The cheaper OpenAI models end early.** Terra gave a final answer after 31 steps over its two attempts, each time listing the work still undone (Go port, golden corpus, cold path, Lean, viz). Codex exec ends at the model's final answer. Luna did more (96 steps) but reached only half the requirements.
- **Rung 0 is a suspected HARNESS fault, not a capability reading.** Hermes' lcm engine compacted 3 times (12:12–13:11), then not once in the last hour while the prompt grew to the window limit. Its stored token estimates look far below the real message sizes: at most 10.8K tokens per message, against messages of up to 245K characters. So it may never have seen the prompt cross the threshold. The rung wrote 9 Rust crates, a Go dir and SPEC.md, none of which were judged. Next step: diagnose, and rerun with a lower threshold, before reading anything into the local rung.
- **Ladder order is not capability order on this task.** Haiku (\$1.57) matched Opus (\$7.83) at a fifth of the cost, and Sonnet scored below both. A cold-start ramp with a 34/35 bar would have stopped at Haiku.

**Harness fixes from this run:**
1. **`retort rescore` (inside `recover`) resurrected spec-gate failures.** It reclassified status from the mechanical scorers alone, so every rung whose tests ran became "completed RECOVERED", whatever its coverage. That was also the cause of exp-106's status flip: rescore, not reevaluate. Fixed: a run the spec gate rejected stays failed while its stored coverage is below 1.0. A tooling false-fail ("tests did not run") still recovers.
2. **`retort aggregate` missed the ramp's rung databases**, which sit two levels below the experiment. Fixed; the rung rows are labelled like `experiment-107-plausibility-ramp-ramp-rung2-claude-haiku-5-5`.
3. **The summed-spend fix (#76) worked live** on its first five second-try runs, recording attempt 1's share alongside the total.

**Next:**
- (a) Diagnose rung 0's compaction and rerun it.
- (b) A coverage-bar ramp (`success: {rule: coverage, min: 0.97}`), which these numbers say would stop at Haiku.
- (c) Test whether `medium` effort gets Haiku or Opus over R29, or one prompt sentence saying network fetches are allowed.

## exp-108 — plausibility ramp WITH the ruvnet-brain MCP (`tooling: ruvnet-brain`) — DONE 2026-12-15

**Why.** exp-107's two best rungs (Haiku, Opus 5.5 `low`) both stopped at 34/35, and both missed R29. That requirement needs ruVector pinned at 36563ff. Neither agent tried to fetch it; each wrote an in-crate stand-in. The hypothesis is that the agents lacked *knowledge* of how to use ruVector, not the *ability* to use it.

**Treatment (built 2026-12-15).** A new level of the existing `tooling` factor: `ruvnet-brain`. It gives every agent the same one MCP server: the ruvnet-brain plugin's `mcp/server.mjs`, with the tools `search_ruvnet`, `ruvnet_registry_latest`, `ruvnet_cli_help` and `ruvnet_cli_run`. Each harness gets it its own way: Claude through `--mcp-config` (still strict, and none of the plugin's hooks or skills), Codex through the run's clean `CODEX_HOME/config.toml`, Hermes through `mcp_servers:`, which is removed again before any non-brain run. The agents also get one prompt paragraph. It names the tool, says to use it to find how to fetch, build and call RuvNet libraries, and says (user, 2026-12-15) **"Leverage and extend ruVector and the other RuvNet libraries: depend on the real library and add what is missing on top of it — do not create a new, separate implementation."** Provenance records the server's plugin version and commit under `harness.tooling_mcp`. `agent_context` counts the server's calls as treatment only for runs at this level, so exp-57..60's *leaked* brain calls still count as host context. See `src/retort/playpen/tooling_mcp.py`.

**Brain version.** Updated before the smoke test (user: "make sure the brain is up to date before running"). Software 5.0.0 → 5.5.9 runtime, Claude plugin 5.5.10 (commit 5d174aa); the knowledge base was rebuilt 2026-12-13 (was 2026-11-30). Doctor: green, 3 advisories. **Re-run `npx ruvnet-brain@latest --update` and `--doctor` right before launch,** and record the versions.

**Smoke (2026-12-15, `scripts/smoke_tooling_mcp.py`).** Each ladder stack ran through the real `provision` → `execute` path, with a lookup-only probe. Pass means three things: the server connected, the brain's own server-side ledger (`evidence.jsonl`) logged searches during the run, and ANSWER.md names the commit and cites `ruvector/crates/...` paths. **All six passed:**

| stack | server connected | `search_ruvnet` calls (transcript) | brain ledger | ANSWER.md grounded | time |
|---|---|---|---|---|---|
| Haiku 5.5 `low` | ✓ | 2 | 2 | ✓ (4 `ruvector/crates/…` paths, flags the `rev` as unverified) | 18 s |
| GPT-6 Luna `low` (codex) | ✓ | 2, completed, with results | **0** — the ledger missed them; the transcript holds the returned text | ✓ | 39 s |
| GPT-6.1 Terra `low` (codex) | ✓ | 2 | 2 | ✓ | 28 s |
| Sonnet 5.5 `low` | ✓ | 1 | 1 | ✓ | 16 s |
| Opus 5.5 `low` | ✓ | 1 | 1 | ✓ | 17 s |
| Hermes + Qwen4-35B MTP (local) | **✗ (see correction below)** | **0** | 14, not Hermes': other sessions' searches | ✓, from web search, not the brain | 521 s, mostly model load |

**CORRECTION (2026-12-15, found by the exp-109 smoke): the Hermes row was a false pass, and only five of the six passed.** Hermes' MCP server never connected. Its log shows `InstallError: python: install failed: TarFile.extractall() got an unexpected keyword argument 'filter'`: Hermes' package manager (`pm/store.py`) needs Python ≥ 3.11.4, and its venv ran 3.11.0. The 14 ledger searches came from other clients of the same brain (the brain's ledger is machine-wide, and the Claude session driving the smoke was searching at the time). The grounded answer came from Hermes' web search. The smoke now decides on the agent's OWN successful calls (Hermes' session file); the ledger is informational. Hermes' venv was rebuilt on Python 3.12.13 with the identical package set (old venv kept as `.venv-py3110`), after which Hermes registered the brain's 4 tools and made 2 successful searches. No exp-108 result is affected: the Hermes rung did not run.

Each agent's search results reported the brain's ruvector store as 17 days old, even after the update. It is the newest corpus published; record it.

**A harness bug the smoke found:** `codex exec` blocks forever on *"Reading additional input from stdin..."* when its stdin is a non-TTY that is merely open. The first smoke driver, launched from a background shell, hung Luna for 5 minutes with zero output. Fixed: the agent process now always gets `stdin=/dev/null` (`_run_with_progress_guard`). Earlier runs started under nohup were unaffected, which is why this stayed hidden.

**Hermes rung dropped for exp-108** (user: skip Hermes if it doesn't seem plausible). Its MCP smoke was reported as passed; it had not (see the correction above). Separately, exp-107's rung 0 died at a full 262K context after 184 min, from a suspected lcm compaction fault that has not been diagnosed. Re-running it before that is fixed costs about 3 h for a result that can't be read. It returns once the compaction diagnosis is done.

**Design.** As exp-107 (same ladder minus the Hermes rung, so 5 cloud rungs Luna → Haiku → Terra → Sonnet → Opus; n=1, fresh workspace per rung, 240 min / stall 40 / 600 turns, Lean preflight, `low` effort), with `tooling: ruvnet-brain` as the only change. Success bar: still a FULL UNATTENDED PASS. Also record, per rung, whether it **depends on** ruVector (Cargo.toml git dep at 36563ff) rather than reimplementing it, and how many `search_ruvnet` calls it made.

**Hypothesis.** R29 clears on at least Haiku and Opus, giving the first 35/35. If the brain is used but R29 still fails, the cause is the dependency itself (it doesn't build at 36563ff, or the API doesn't fit the cold-path traits), not a lack of knowledge. Either result is informative. Risk: the brain's extra prompt text and tool output add context, and could cost the cheaper rungs requirements they met before. Compare per-requirement against exp-107.
**Result: R29 FELL, BUT NOTHING ON THE LADDER PASSED. Total \$13.72 over five rungs, 81 min of agent time** (exp-107's five cloud rungs: \$11.88). The brain did what it was for. The two Claude models that missed only R29 last time (Haiku, Opus) both looked up ruVector and **depended on the real library at 36563ff**, and the judge marked R29 met for both. Neither reached 35/35: each lost a different requirement instead.

| rung | stack | outcome | coverage | exp-107 | R29 | depends on ruVector? | brain calls (att. 1 / 2) | cost | agent time |
|---|---|---|---|---|---|---|---|---|---|
| 0 | GPT-6 Luna `low` (codex) | spec fail | 0.457 (16/35) | 0.514 | ✗ | no | ~3 / 0 | \$0.10 | 12.4 min |
| 1 | Haiku 5.5 `low` | spec fail | 0.857 (30/35) | **0.971** | **✓** | `ruvector-graph` | 0 / 1 | \$0.76 | 14.0 min |
| 2 | GPT-6.1 Terra `low` (codex) | spec fail, stopped early | 0.429 (15/35) | 0.457 | ✗ | no | 1 / 1 | \$0.15 | 3.6 min |
| 3 | Sonnet 5.5 `low` | spec fail | **0.943 (33/35)** | 0.829 | ~ partial | `ruvector-mincut` only | 0 / 1 | \$3.39 | 19.7 min |
| 4 | Opus 5.5 `low` | spec fail | **0.971 (34/35)** | 0.971 | **✓** | `ruvector-core`, `ruvector-mincut`, `cognitum-gate-kernel` | 1 / 0 | \$9.31 | 31.5 min |

Every rung again needed the self-repair attempt, so none could have counted.

- **R29 is no longer the wall, for the Claude models.** In exp-107 every rung wrote an in-crate stand-in, and none tried a fetch. With the brain, Opus pulled three ruVector crates at the pinned rev (`crates/plausibility-memory/Cargo.toml`) behind its Topology / Coherence / Clusterer traits, and detected hazards 2/4/9. Haiku used `ruvector-graph`. Sonnet wrapped `ruvector-mincut` for `Topology`, but still wrote "dep-free stand-ins" for Coherence / Absence / Clusterer (judge), which is exactly what the extend-don't-reimplement line forbids. So: partial.
- **One or two searches were enough.** No rung made more than about three brain calls in an attempt. The knowledge gap was narrow (where is it, which crate, how to pin it), and a single grounded answer closed it.
- **Opus's wall moved to R34.** Its Lean 4 model (`spec/lean/Plausibility.lean`) is executable, carries real proofs (`confidence_le_255`, `rungTarget_mono`, …), and Go tests against its output. But it models only the pure decision functions, not the observe/tick/flush state machine, and `expected.jsonl` is written by the Rust reference, not by Lean. Its own README calls that "the main gap". exp-107's Opus had R34 met. That is the same stack, n=1, so this is run-to-run variance in how far the Lean model got, not an effect of the brain.
- **Haiku dropped four requirements while gaining R29.** It is missing R27 (viz), R32 (control filter), R33 (model filter) and R34 (Lean), with its README listing them as "Not started". It also spent half of exp-107's \$1.57. Either the integration work used up the budget it spent on those crates last time, or this is n=1 variance. One run cannot separate the two.
- **The OpenAI rungs are unchanged.** Luna and Terra both searched the brain, but neither added the dependency, and both again ended early with most of the spec unbuilt (Terra in 3.6 min). For them, the brain does not address the real limit.
- **Sonnet improved the most** (29 → 33/35), with no requirement missing outright: R16 and R29 are partial.
- **A coverage-bar ramp at 0.97 would stop at Opus here**, and at Haiku in exp-107. That bar is still the cheap way to report the minimum stack for this task.

**Harness notes from this run:** `tooling` is a recorded factor, and the aggregated rows carry `tooling=ruvnet-brain`. Provenance holds the server at plugin 5.5.10 / commit 5d174aa. The `stdin=/dev/null` fix held: both Codex rungs ran under the ramp driver without blocking.

**Next:**
- (a) Replicate the two 34/35 stacks (Opus, Haiku) with the brain at n=2–3, before reading anything into Haiku's drop or Opus's R34 regression.
- (b) The Lean requirement (R34) is now the most common miss among the strong rungs: Haiku, and Opus this time. Check whether TASK/ADR 4 makes it clear that the Lean model must cover observe/tick *and* produce `expected.jsonl`.
- (c) Hermes rung: diagnose exp-107 rung 0's lcm compaction stall first. Its MCP smoke was a false pass (see the correction above), fixed before exp-109.

## exp-109 — metaharness DEVELOP on plausibility-from-docs: staged, learning, Lean as a new language  — DONE 2026-12-16

**Intent.** Make metaharness the driver of a development task instead of a measuring ramp.
`retort metaharness develop` hands `develop.yaml` to `@metaharness/router`'s new `develop()`
(ruvnet/metaharness#588, ADR-326/327/328, vendored as a tarball in `packages/retort-route/vendor/`
until released). The task is split into three stages in milestone order, each with its own
requirement subset, ladder and problem key:

| stage | requirements | continues from | prior from optimal.json (rest-api-crud) |
|---|---|---|---|
| rust | R1–R22 (spec, simulator, Rust hot path) | — | Haiku 5.5 low (the rust route) |
| go | R23–R25 (Go port + OTel processor) | rust's best work | local Qwen3-Coder-Next 80B under Hermes (the go route) |
| lean | R34 (Lean 4 executable model) | go's best work | **none**: a new language, climbs cold |

**Design.**
- **Ladder** for every stage: local Hermes Qwen3-Coder-Next (m80, $0, no effort dial), then Haiku 5.5, Sonnet 5.5 and Opus 5.5, each at low and then medium effort.
- **Priors**: optimal.json's rest-api-crud routes are seeded into Darwin `SimMemory` as successes on `rest-api-crud:<lang>`, and with `similarStart` a stage starts on its language's route rung. The bridge counts only same-language records as similar: the task name alone would leak the Go winner into Lean.
- **Attempts**: each attempt is an ordinary `retort run` (`--no-second-chance`; `--seed-from` the earlier stage's archived run), judged by the pinned evaluator. The stage is met only if the judge's `findings.jsonl` reports none of its requirements missing or partial; findings.jsonl was checked against coverage on exp-108 (5 unmet = 30/35, 2 unmet = 33/35).
- **Other settings**: every attempt runs the rust cell with `tooling: ruvnet-brain` as in exp-108, a 90 min / stall 25 / 400-turn budget, n=1, and a total budget cap of **$40**.

**Hypotheses.**
- (1) The Go stage starts on Hermes, as the prior says.
- (2) Rust R1–R22 passes at Haiku or Sonnet (in exp-108 Haiku missed only R6 in that range).
- (3) Lean is the hard stage: Opus 5.5 low in exp-108 got R34 only partial (no observe/tick in Lean, expected.jsonl written by Rust), so Lean may need Sonnet or Opus at medium, or may not pass at all.
- The learned Lean route, if any, goes into optimal.json through `retort report optimal --routing-json`. It is published as a stage-scoped, n=1 route.

**Pre-launch checks (2026-12-15).**
- **Dry run.** `retort metaharness develop --dry-run` gives Rust starting at Haiku low, Go starting at local Hermes Qwen3-Coder-Next (both `similar-success`), and Lean starting at the bottom of its ladder (`ladder-start`).
- **Hermes smoke (m80 + brain).** The first run FAILED: Hermes' MCP launcher could not start any server, because Hermes' venv was on Python 3.11.0 and its package manager needs `tarfile` `filter=`, which arrived in 3.11.4. That same failure made the exp-108 Hermes smoke a false pass; see the correction there. Hermes' venv was rebuilt on **Python 3.12.13 with the identical 105-package set**; the old venv is kept as `.venv-py3110`. Re-smoke: 4 brain tools registered, 2 successful `search_ruvnet` calls in Hermes' own session, a grounded answer, 232 s.
- **Smoke script fixed.** It now decides on the agent's own successful calls. The brain's ledger is shared by every client on the machine.
- **Brain.** Runtime 5.5.9, plugin 5.5.10 @ 5d174aa, the same as exp-108; doctor green.
- **Router.** `@metaharness/router` is the PR #588 branch at aeaeccc0 (vendored tarball), and `@metaharness/darwin` is 0.16.1.

**Write-up.** A metaharness-blog.md section on the learning path: what each stage tried, where it failed and why, the memory's plan for the next run, and the Lean route.

**Result: ALL THREE STAGES MET. 15 attempts, \$19.78 of the \$40 budget, 5 h 25 min** (07:31–12:56 UTC). Termination `success`.

| stage | # | rung | verdict | unmet | cost | min | turns |
|---|---|---|---|---|---|---|---|
| rust | 0 | Haiku 5.5 `low` (prior: rest-api-crud rust) | fail 21/22 | R5 partial | \$0.91 | 14.2 | 52 |
| rust | 1 | local Qwen3-Coder-Next (Hermes, m80) | crash | `Model generated invalid tool call: todo_list` ×3 | \$0 | 2.7 | 9 |
| rust | 2 | Haiku 5.5 `medium` | fail 20/22 | R5, R19 | \$1.07 | 15.7 | 61 |
| rust | 3 | Sonnet 5.5 `low` | fail 20/22 | R19, R20 | \$1.61 | 10.3 | 24 |
| rust | 4 | Sonnet 5.5 `medium` | fail 21/22 | R20 (non-atomic swap) | \$1.91 | 12.2 | 23 |
| rust | 5 | **Opus 5.5 `low`** | **met 22/22** | — | \$3.32 | 12.7 | 32 |
| go | 0 | local Qwen3-Coder-Next (prior: rest-api-crud go) | crash | oMLX memory guard, 49.5 GB of 51.8 GB, 1.5 M tokens | \$0 | 24.9 | 25 |
| go | 1 | Haiku 5.5 `low` | fail 2/3 | R25 partial | \$0.29 | 6.3 | 24 |
| go | 2 | Haiku 5.5 `medium` | fail 2/3 | R25 partial | \$0.95 | 12.2 | 74 |
| go | 3 | Sonnet 5.5 `low` | fail 2/3 | R25 partial | \$0.92 | 4.6 | 22 |
| go | 4 | Sonnet 5.5 `medium` | fail 2/3 | R25 partial | \$1.25 | 5.9 | 31 |
| go | 5 | Opus 5.5 `low` | fail 2/3 | R25 partial | \$2.42 | 8.2 | 24 |
| go | 6 | **Opus 5.5 `medium`** | **met 3/3** | — | \$4.52 | 16.7 | 41 |
| lean | 0 | local Qwen3-Coder-Next | crash | oMLX memory guard, kv_len 101,588, predicted peak ~49.5 GB | \$0 | 28.5 | 61 |
| lean | 1 | **Haiku 5.5 `low`** | **met 1/1** | — | \$0.62 | 11.9 | 40 |

- **H1 confirmed:** Go started on the local model, from the rest-api-crud prior. It crashed on memory, not code.
- **H2 refuted:** Rust R1–R22 needed Opus 5.5 `low`. Haiku and Sonnet at both levels each missed one or two requirements (R5 simulator scope, R19 UNCHECKED marking, R20 atomic threshold swap).
- **H3 refuted:** Lean was the cheapest stage. Haiku 5.5 `low` met R34 for \$0.62 on top of the Rust and Go code. Verified by hand in a scratch copy: `lake build` succeeds (31 jobs); after `rm -rf .lake`, `spec/lean/scripts/generate-corpus.sh` reports that the Lean output matches the manifest on all 11 scenarios (00-clean … 10-degradation), with producer `lean-model`. The Rust core passes the same corpus (R21).
- **Escalating without feedback is waste.** All five failed Go rungs missed the same clause: R25's fail-open recovery from a panic, passing UNCHECKED (ADR 7, `0007-fail-open-and-bounded-state.md:12`, and R25's how_to_verify). The diagnosis was in memory after attempt 1, but no later attempt saw it. That cost \$5.83. ADR-327's repair stage runs only after a whole climb has failed, so it never ran. **Fixed 2026-12-16** (metaharness 3679e593, ADR-327 decision 5): every attempt now gets the earlier diagnoses, and retort repairs the best failed attempt with its judge findings (`repair: true`, `feedback_limit: 5` in develop.yaml; on by default).
- **The local rung failed three times on harness limits.** Hermes stops after three invalid tool calls. On a continued codebase, the context grew until oMLX's `--memory-guard-gb 54` aborted the request. Routine-task priors do not carry over to a large codebase.
- **The memory's plan for the next run** (`plan_after`): Rust starts at Opus `low`, Go at Opus `medium`, and Lean at Haiku `low`. Every rung below each start is skipped as `below-known-success`.
- **Whole-spec coverage of the final build: 0.771 (27/35).** It misses exactly R26–R33, which no stage covered. R35 is met.
- **optimal.json:** `retort report optimal --routing-json` now merges develop routes (`retort.reporting.develop_routes`) for (task, language) pairs with no whole-task route: plausibility-from-docs/rust (Opus `low`), go (Opus `medium`) and **lean (Haiku 5.5 `low`, \$0.62, 11.9 min, n=1, rung 2 of the climb)**. Each carries `scope` and `source`.

**Post-run deviations, deliberate:**
- `retort recover` was NOT run. Its reevaluate step re-judges and would rewrite the `findings.jsonl` the router acted on.
- Stage DBs are NOT in master.db. A stage attempt is judged on the whole spec, so it would read as a failing whole-task run. `collect_runs` does not glob `stages/`, and a test pins this. `--health` lists develop experiments separately.
- `retort diagnose` on every attempt: 0 HARNESS, 0 TOOLING, all GENUINE. The oMLX aborts are classed GENUINE, so they are recorded here as serving-layer limits.

**Next:**
- (a) ~~Add the repair stage~~ Done 2026-12-16 (in-climb feedback + repair). Re-run the Go stage from scratch with an empty memory to see whether Haiku or Sonnet, with feedback, clears R25.
- (b) Stage R26–R33 so a full develop run can reach 35/35.
- (c) Re-run with the learned memory to test whether `plan_after` holds (n=2 on each learned start).
- (d) Local rung on a continued codebase: test a larger memory guard or a compaction threshold below the guard's ceiling, before the local model is trusted as a prior there.

## exp-110 — metaharness DEVELOP, Go stage only, WITH in-climb feedback + repair  — DONE 2026-12-16

**Intent.** Measure the fix for exp-109's main waste. In exp-109's Go stage, five rungs in a row (Haiku `low`/`medium`, Sonnet `low`/`medium`, Opus `low`) failed the same clause of R25: recover from a panic by passing the data through UNCHECKED. None of them saw the first failure's diagnosis. That cost \$5.83 before Opus `medium` met the stage (\$10.34 for the whole stage). The router now gives every attempt the earlier failure diagnoses and the climb's best failed attempt (ruvnet/metaharness#588 @ 3679e593, ADR-327 decision 5). With `repair: true`, retort builds the next attempt on that best failed code and shows it the judge's evidence and suggested fix.

**Design.**
- **Control:** exp-109's Go stage (no feedback).
- **Same as exp-109:** the starting code (`seed_from` exp-109's Rust winner, Opus 5.5 `low`, 22/22), the stage-go prompt, the `rust` cell, `tooling: ruvnet-brain`, 90 min / stall 25 / 400 turns, `--no-second-chance`, and the pinned judge.
- **Ladder:** Haiku 5.5 → Sonnet 5.5 → Opus 5.5, each at `low` then `medium`. The local Hermes rung is left out: on this codebase it hit oMLX's memory guard after 25 minutes in exp-109, and a crashed attempt is never a repair base.
- **Memory:** fresh, with no priors, so the climb starts at Haiku `low`.
- **Run size:** n=1, with a \$15 budget cap.

**Hypotheses.**
- (1) Haiku `low` fails R25 again, as in exp-109 (\$0.29).
- (2) With the judge's evidence and fix, the next rung (Haiku `medium`, repairing) clears it, and the stage is met for under \$3. That is against \$10.34, and before any Opus rung.
- (3) If Haiku `low` fails something else instead, the comparison is weaker. The test is then whether the repair attempt clears *whatever* the judge reported.
- **Falsified if** the climb still needs Opus, or if repairs keep failing the same clause despite being told the file, line and fix. Either would mean feedback is not enough and the limit is capability.

**Pre-launch checks (2026-12-16).**
- **Dry run:** `ladder-start`, Haiku `low` first, six rungs, with the seed resolved to exp-109's Rust winner.
- **Feedback reaches the agent:** the stage prompt is read from the attempt's own `prompts/`, and unit and bridge tests cover the appended section. On the first repair attempt, the live `claude` process's prompt argument will be checked for the REPAIR section.
- **Environment:** Claude Code 2.1.346 and ruvnet-brain 5.5.10 @ 5d174aa, the same as exp-109. No other run is live and there are no orphans.

**Result: HYPOTHESIS 2 CONFIRMED. Stage met in 2 attempts for \$0.47 and 8.4 min of agent time**, against exp-109's 7 attempts and \$10.34 (22× cheaper). Run 18:50–19:11 UTC.

| # | rung | seeded from | feedback | verdict | cost | min | turns |
|---|---|---|---|---|---|---|---|
| 0 | Haiku 5.5 `low` | exp-109 Rust winner | none | fail 2/3: R25 partial ("attaches all verdict attributes but has no panic-recovery fail-open path") | \$0.45 | 7.0 | 44 |
| 1 | **Haiku 5.5 `medium`** | **a0's code (repair)** | 1 note + a0's R25 evidence and suggested fix | **met 3/3** | **\$0.02** | 1.1 | 19 |

- **H1 confirmed:** Haiku `low` missed the same R25 clause as in exp-109 (there: \$0.29).
- **The feedback reached the agent, verified live:** the running `claude` process's prompt argument held the REPAIR section, naming `processor.go:100` and the judge's fix; `--model claude-haiku-5-5 --effort medium`.
- **The repair is real, verified independently:**
  - `processor.go` now wraps the filter call in `observeRecovered()`, which uses a deferred `recover()`; on a panic it emits `uncheckedRecord()`.
  - On a full copy of the workspace, `go test ./...` passes in `go/core` and `go/processor`. A copy of `go/` alone fails, because the core test reads the corpus at the repo root.
  - The judge's findings list no R23–R25 entries. Whole-spec coverage is 0.743, the same as exp-109's Go winner.
- **Cost check:** \$0.0197 is the CLI's own `total_cost_usd`, at `costBasis: list` (549K cache-read, 36K cache-write and 14K output tokens). Most of the context was already cached from reading the repo.
- **What it means:**
  - The waste in exp-109 was missing feedback, not missing capability. A cheap model that is told the file, the line and the fix closes the gap in one short turn.
  - n=1, but a 22× gap is not run-to-run noise. a0 alone varied \$0.29 → \$0.45 between the two experiments.
- **optimal.json:** the plausibility Go route is now Haiku 5.5 `medium` repairing Haiku 5.5 `low`, priced and timed as the whole chain (\$0.47, 8.4 min, `repair_chain`). It replaces exp-109's Opus `medium` (\$4.52), which stays as the second candidate. `develop_routes` now prices any repair win at its chain, not at the winning attempt alone.
- **Memory's next plan:** start at Haiku `medium` with `known-success`, skipping Haiku `low`. That is optimistic: the success was a repair, and the stored diagnosis says so (`(repairing …)`), but `planLadder` does not yet read that. Recorded as a follow-up for ADR-328.

**Next:**
- (a) Re-run the full three-stage develop (exp-109's design) with feedback + repair, to see the whole-task saving.
- (b) Local rung on Go: Qwen4-35B-A3B (about 20 GB of weights, against the 80B's 45 GB, so it has headroom under oMLX's memory guard) with a scoped workspace, and a prompt line that invites Hermes' `delegate_task` (sub-agents with fresh context, run sequentially on one Mac).
- (c) `planLadder`: treat a repair success as evidence for the chain, not for a cold start at the repairing rung.


## exp-111 / exp-112 / exp-113 — metaharness develop on the pre-release plausibility docs  — DROPPED, 2026-12-18 (never run)

**Planned** on 2026-12-16 as three paired follow-ups to exp-109/110 on the pre-release docs (`plausibility-prerelease`):
- **exp-111:** exp-109's whole three-stage develop with feedback + repair.
- **exp-112:** the Go stage with a local Qwen4-35B-A3B rung that fits in memory, with Hermes invited to use `delegate_task`.
- **exp-113:** the Go stage with feedback pulled from a read-only AgentDB store instead of pushed into the prompt.

Their configs remain under `experiments/adrianco/experiment-111…113-*/`, and both pre-launch smokes passed (agentdb pull path; Hermes + Qwen4 q4cpp).

**Why dropped:** the task moved to the v0.1.0 docs on 2026-12-17, and the owner decided not to spend more runs on the pre-release version. The pairing with exp-109/110 was the only reason to keep them on the old docs.

**Carried forward into exp-114** (the v0.1.0 task): exp-111's feedback + repair across all three stages, and exp-112's Qwen4 q4cpp local rung with the `delegate_task` invitation. exp-113's pulled-vs-pushed question is still open and would need a new experiment on the v0.1.0 task.

## exp-114 — metaharness develop on the v0.1.0 plausibility task  — COMPLETE, 2026-12-19

**Intent:** the first run of the updated `plausibility-from-docs`: the v0.1.0 release docs, plausibility @ `ff01167`, with 21 ADRs and 43 requirements against the pre-release task's 16 and 35. It used `retort metaharness develop` with the best develop setup measured so far.

**Design** (`experiments/adrianco/experiment-114-metaharness-develop-plausibility-v010/`):
- **Stages:** exp-109's three: Rust R1–R22 + R36, Go R23–R25, Lean R34.
- **Ladders:** local → Haiku 5.5 → Sonnet 5.5 → Opus 5.5, each at `low` then `medium`.
- **Unchanged from exp-109:** rest-api-crud priors with `similar_start`, a \$40 budget, `tooling: ruvnet-brain`, and 90 min / stall 25 / 400-turn limits per attempt.
- **Changed from exp-109** (so this is not a clean pair with it):
  - the v0.1.0 task;
  - in-climb feedback + repair (`repair: true, feedback_limit: 5`);
  - Qwen4-35B-A3B on llama.cpp (`q4cpp`) as the local rung instead of the 80B on oMLX, with Hermes invited to use `delegate_task`.

**Smoke (2026-12-18, on exp-114's own workspace):**
- llama-server `/props`: `n_ctx` 262144, temperature 1.0, top_p 0.95, top_k 20, min_p 0, repeat_penalty 1.0, GGUF snapshot `d41263c4`.
- Hermes v0.23.0: ALL PASS in 289 s, with `delegate_task` in the session's tool list.
- Claude Code 2.1.346.

**Result: all three stages met for \$2.74 in 6 attempts, 4 h 29 min.** exp-109 met them for \$19.78 in 15 attempts and 5 h 25 min. Every stage was won by Haiku 5.5.

| stage | attempt | rung | outcome | cost | time |
|---|---|---|---|---|---|
| rust | a0 | Haiku 5.5 `low` | 20/23: R5 partial (a generic 4-series simulator, not the three-zone payment topology), R16 partial (summary records lack the bucket sketch), R36 partial (no Go port, see the caveat) | \$1.13 | 14 min |
| rust | a1 | Qwen4-35B local, repairing a0 | timeout at the 90 min hard wall | \$0 | 90 min |
| rust | a2 | Haiku 5.5 `medium`, repairing a0 with both failure notes | **met 23/23** | \$0.67 | 8 min |
| go | a0 | Haiku 5.5 `low` | **met R23–R25 first time** | \$0.29 | 5 min |
| lean | a0 | Qwen4-35B local | timeout at the 90 min hard wall | \$0 | 90 min |
| lean | a1 | Haiku 5.5 `low` | **met R34** | \$0.64 | 9 min |

**Checked by hand** (a copy of the final workspace, outside the judge):
- `cargo test --workspace`: 62 tests pass.
- `go test` in `go/core`, which runs the port against the golden corpus including the `flood-cluster` fixture, and in `go/processor` (the OTel Collector processor): both pass.
- `corpus verify`: hashes match and the reference reproduces.
- `lake build`: 35 jobs.
- `check_corpus.py`: **the Lean model agrees with the Rust verdicts bit for bit on all 12 scenarios (61,353 records).**
- About 5,500 lines of Rust, 2,800 of Go and 1,200 of Lean.

**Hypotheses:**
- **(1) All stages met for under \$19.78: confirmed, at \$2.74.** With three changes at once, the saving cannot be split between them.
  - Feedback + repair did the work in Rust: Haiku `medium`, handed a0's code and the judge's three findings, met the stage in 8 min for \$0.67. exp-109 climbed six Rust rungs to Opus `low`.
  - Go needed no feedback. Haiku `low` met R25's fail-open clause first time, where in exp-109/110 it missed that clause repeatedly. The v0.1.0 docs' ADR 8 amendment (cold path over gRPC, fail-open) may state it more plainly. n=1.
- **(2) Rust would be harder than in exp-109: refuted.** It took 2 cloud attempts instead of 6, though a0 missed R5 as exp-109's Rust rungs did.
- **(3) The local rung completes without a memory abort: half.**
  - There was no memory abort. llama-server held the context up to 217,554 tokens.
  - But both local attempts hit the 90-min wall. The server log shows 161 of the 180 minutes spent *generating*: 462k tokens at 48 tok/s, about 3k tokens per reply, one of 35k. Prompt processing took 15 min. Qwen4 is generation-bound on this task, not stuck. The Lean attempt had written a Lean project (`lakefile.lean`, `Model.lean`, `Test.lean`) when it was killed.
  - `delegate_task`: **counted, not inferred** (recovered 2026-12-19 from Hermes' session store, by workspace `cwd`; see Next (c)). Each local attempt called it exactly once, and the sub-agent did most of the work. These are the two context drops seen in the server log, from about 175k to about 16k.
    - Rust a1: the sub-agent ran 50 min (58 tool calls, mostly `patch`, `read_file` and `execute_code`) and reported **completed**: "corpus verified, all tests pass" with 53 `cargo test` passes. The parent was still running when the wall killed it 9 min later.
    - Lean a0: the sub-agent ran 55 min (53 tool calls, 50 API calls, 6.1M input and 146k output tokens) and was **interrupted** by the kill. It spent the time writing small Lean probe programs (nine of them, e.g. "probe8: sorting, append") to check the Lean 4 API it was unsure of before writing the model. So Qwen4 can write Lean, but it verified each construct empirically, and the real model was never written: the workspace held only a `lakefile.lean` and a 3-line `main` stub.

**Caveats:**
- **R36 was scoped wrongly (my design error).** Its check needs the near-duplicate-flood fixture to pass in *both* Rust and Go, but the stage plan gave it only to the Rust stage.
  - The Rust a0 judge therefore marked it partial for a missing Go port that stage was told not to build. The a2 judge then passed it with no Go code, which is lenient.
  - The finished build does meet R36 in both languages (checked above).
  - Next time, give R36 to the Go stage, or to both.
- **The local rung cost no money but used 3 of the 4.5 hours.** The cloud attempts alone took 36 min.

**optimal.json:** `plausibility-from-docs` now has stage routes, all Haiku 5.5:
- Rust: `medium` repairing `low`, priced as the chain, \$1.80.
- Go: `low`, \$0.29.
- Lean: `low`, \$0.64.

The pre-release routes stay under `plausibility-prerelease`.

**Memory's next plan** (`develop.log`): Rust starts at Haiku `medium` (`known-success`), skipping the local rung and Haiku `low`. Go and Lean start at Haiku `low` and skip the local rung. That is ADR-328's open follow-up again: a repair success is read as a cold-start success at the repairing rung.

**Next:**
- (a) A 90-min wall is too short for a 48 tok/s thinking model on a stage this size. Either give the local rung a longer wall, or drop it from develop ladders for large tasks. Measure which before choosing.
- (b) Fix the stage scope for R36.
- (c) **Done 2026-12-19:** a killed Hermes run now exports its sessions (the oneshot session and any `delegate_task` sub-agents) found by workspace `cwd`, because a killed run writes no `.hermes_usage.json` to carry the session id. The two exp-114 transcripts were backfilled into the local archive (run archives are not committed).
- (b) **Done 2026-12-19:** `tasks/plausibility-from-docs/README.md` now gives the recommended staging, with R36 in the Go stage.
- **Decision 2026-12-19 (user):** (a) is skipped. The local rung is parked for large develop stages until the local agent's work context can be isolated (a narrower slice of the task per attempt).

## exp-115 + exp-116 — the two new models from the 2026-12-18 scan  — COMPLETE, 2026-12-20

Planned 2026-12-19 (the plan, with versions and smoke results, is kept below). Driven one cell at a time by `scripts/drive_exp115_116.py` with `retort run --rows N`. It ran from 2026-12-19 19:25 to 2026-12-20 04:28 PST, clear of the ~08:06 daily scan, and every cell recorded on its first try. Smoke cells are in each experiment's `smoke/` dir and are not counted below.

### exp-115 — GPT-6.3 Astra `low`, 13 languages × 2 tasks (codex-cli 0.179.0)

**Result: 24/26, failing only C# in both tasks. 9–13% cheaper per task than 6.2 Astra (exp-98), at the same list price and the same wall-clock time.**

| task | 6.3 pass | 6.2 pass | 6.3 cost (13 cells) | 6.2 cost | mean time 6.3 / 6.2 | tokens 6.3 / 6.2 |
|---|---|---|---|---|---|---|
| rest-api-crud | 12/13 | 13/13 | \$3.90 | \$4.47 | 109 s / 107 s | 2.48M / 2.61M |
| brazil | 12/13 | 12/13 | \$9.85 | \$10.80 | 255 s / 255 s | 6.62M / 6.98M |

- **Java on brazil passed only on the self-repair retry**, which counts half, so the board scores 6.3's hard grid 11/13 at 1.00 (pass-proportion 0.88). 6.2's routine swift was likewise a retry pass.
- **C# failed the same way in both tasks, after the self-repair retry.** 6.3 wrote its tests as a console program (`PASS health`, `PASS lifecycle`, …) and wired it into `dotnet test` with an `AfterTargets="VSTest"` exec, instead of using xunit/NUnit/MSTest. So `dotnet test` discovers no tests, and `retort diagnose` classes it GENUINE. It is a model choice, not the offline sandbox: the agent listed `~/.nuget/packages`, which holds xunit 2.9.3 and Microsoft.NET.Test.Sdk, before choosing not to use them. 6.2 Astra used xunit on rest-api-crud (pass) and also had no test framework on brazil C# (its one miss in exp-98).
- **The hypothesis held:** about all cells pass, and 6.3 is not dearer than 6.2. It is cheaper. Most cells cost \$0.21–0.37 on rest-api-crud and \$0.61–0.79 on brazil; java and C# (\$0.96–0.98 on brazil) are dearest.
- **`agent_steps` is not comparable with exp-98.** codex 0.179 logs a new `tool_call` item (14 per run on average) that 0.171 did not, so steps rose from 10–18 to 25–47 per run. Counted like for like, 6.3 ran 13.5 shell commands per run against 6.2's 10.9.
- **Featured?** No. It is not the cheapest 1.00 in any cell (Haiku 5.5 and Luna stay cheaper), so 6.3 replaces 6.2 as the Astra row and nothing else moves.

### exp-116 — Muse Glimmer 1.5 30B (dense, INT4 Q4_K GGUF) on llama.cpp 1.2.0 + Hermes v0.23.0

**Result: 13/13 on rest-api-crud and 3/3 on brazil, all at n=1, inside the walls, with no retry and no stall kill.** It is the first local stack to clear all 13 languages in one pass at the 60-min wall. Qwen4-35B-A3B in the same arm (exp-100) passed 10/13; objc, erlang and elixir hit the wall and passed only with a 120-min wall or repeats.

| language | Muse s | Muse turns | Qwen4 s | Qwen4 turns |
|---|---|---|---|---|
| python | 884 | 20 | 267 | 17 |
| typescript | 595 | 20 | 281 | 18 |
| csharp | 616 | 20 | 471 | 39 |
| go | 583 | 18 | 479 | 17 |
| cpp | 1511 | 37 | 856 | 35 |
| java | 734 | 26 | 892 | 24 |
| rust | 622 | 25 | 1099 | 24 |
| clojure | 639 | 29 | 2300 | 60 |
| c | 862 | 25 | 2451 | 39 |
| swift | 1293 | 49 | 2615 | 92 |
| objc | 1140 | 26 | wall (3602) | — |
| erlang | 1820 | 81 | wall (3602) | — |
| elixir | 1222 | 54 | wall (3603) | — |
| **brazil** python / go / ts | 2641 / 3160 / 2220 | 43 / 48 / 54 | 1792 / 1979 / 4029 | 59 / 49 / 92 |

- **The hypothesis (about 6/13, decided by speed) was wrong, and the reason is turns, not speed.** Muse generates at 15.9 tok/s, a third of Qwen4's 48, and is 1.2–3.3× slower on the easy languages. But on the hard ones it does not wander: swift took 49 turns against Qwen4's 92, clojure 29 against 60, and erlang finished in 81 turns where Qwen4 at the 120-min wall needed 209. Total routine time was 3.5 h against Qwen4's 6.3 h. A smoke test on python measured speed only, which is the language where Muse is relatively slowest.
- **Where the time goes** (llama-server's own per-call timings, the new serving-log telemetry, backfilled): 159k generated tokens over 457 calls, about 350 tokens per reply. **Decode was 80% of the agent's time (9,979 s of 12,521), prefill 13%**, tools the rest. It is generation-bound at the template-default `reasoning_effort` (xhigh). A run at `high` or `medium` is the obvious way to speed it up, and needs measuring.
- **Context was never the constraint.** Peak context was 28–74K on routine (erlang highest) and 78–96K on brazil, under 37% of the 262K window, and **LCM never compacted** (0 summary nodes in every run).
- **Cost:** \$0 in API spend, like every local row. Brazil 3/3 here matches Qwen4's 3/3 on those languages.
- **Caveat:** exp-116's brazil `stacks.yaml` kept exp-100's serving-log path, so its server lines were appended to `~/.retort/llama-exp100-brazil.log` (the last 3 of its 4 server launches). The GGUF loaded there is Muse's (rev `916bf4e6`); only the file name is wrong.

**What changed in retort while writing this up (2026-12-20):**
- **Hermes runs now record context.** The llama.cpp peak-context regex matched `n_prompt_tokens`, a line llama.cpp 1.x never prints, so no llama.cpp run since exp-90 had a peak context. The prompt is now derived per call: end-of-call `n_tokens` minus the call's generated tokens. Hermes runs also record `mean_context_tokens` (prompt tokens / API calls), `compactions` (LCM summary nodes of the run's sessions, sub-agents included), and, on llama.cpp, `serving_calls`, `prefill_seconds` and `decode_seconds`.
- **Backfill:** `scripts/backfill_hermes_context.py` wrote mean context and compactions into 335 archived Hermes runs across 53 experiment dirs, and the serving-log metrics into exp-116, whose server was restarted for each cell, matched to each run by Hermes' own call count. Older experiments shared one server across cells, so they get no backfilled peak. Older Hermes left cache reads out of `input_tokens`; the parser detects that from the file's own total. 28 archived runs compacted (most on brazil, at about 110–160K mean context). 15 pre-2026-12-14 second-try runs have a peak covering only the repair attempt, so their mean exceeds it; they are left as recorded.

**Next:**
- (a) Muse Glimmer 1.5 at `reasoning_effort: high`/`medium` on the routine grid: it is decode-bound, so fewer reasoning tokens may cut time without costing passes.
- (b) Muse on the local rung of a develop ladder (exp-114's role), now that it clears the hard languages. That is still parked by the 2026-12-19 decision until the work context can be isolated.

### The plan as written, 2026-12-19

Run in this order, one cell at a time, by `scripts/drive_exp115_116.py`. It uses the new `retort run --rows N`
to start each cell only if it cannot overlap the ~08:06 daily scan, and retries a cell that went unrecorded
(exp-98 ran out of Codex quota twice).

**exp-115 — GPT-6.3 Astra (OpenAI, 2026-12-11) at `low`, 13 languages × both tasks, n=1** (`experiments/adrianco/experiment-115-gpt63-astra/`).
- **Design:** an exact copy of exp-98's Astra arm. Only the model changes. The control is `gpt-6.2-astra` low from exp-98: routine 13/13, brazil 12/13 (C# miss), brazil mean 255 s.
- **Versions:** codex-cli **0.179.0** (exp-98 ran 0.171.0; upgraded from 0.177.4 today); judge opus-4.8 via Claude Code 2.1.346, as in exp-98.
- **Smoke, 2026-12-19:**
  - The id resolves. Effort reaches the model: 20 reasoning tokens at `low` vs 230 at `high`, both 297200.
  - Usage, including cached input, is reported. `pricing.py` row added ($8 / $0.40 / $40, unchanged from 6.2).
  - One brazil Rust cell through retort passed: 207 s, $0.62, coverage 1.00. That cell used external crates, so the 0.177+ "approval requests are rejected" notice does not break dependency builds.
- **Hypothesis:** same list price as 6.2, so cost and clock decide it. 6.3 Astra passes ~all 26 cells, and is no more than 10% dearer per cell than 6.2 Astra (point releases have gone both ways: 6.2 Astra 2–3× cheaper than 6 Astra; Fable 5.2 dearer than 5.1). Featured only if it becomes the cheapest 1.00 in some cell.

**exp-116 — Muse Glimmer 1.5 30B (Meta, 2026-12-18), dense, local** (`experiments/adrianco/experiment-116-muse-glimmer-15/`).
- **Design:** an exact copy of exp-100's llama.cpp arm: Hermes v0.23.0, 60 min wall / 25 min stall on routine, 150 / 40 on brazil.
  - Phase A: rest-api-crud × 13 languages, n=1.
  - Phase B: brazil python/go/typescript, only if A passes ≥ 10/13.
  - The control is Qwen4-35B-A3B q4cpp in this same arm of exp-100: 10/13 at the 60-min wall (objc, erlang and elixir hit it; 13/13 came later with repeats and a 120-min wall). Glimmer 1.0 was never measured (its MLX quant emitted no tool calls).
- **Stack:** first-party INT4 Q4_K GGUF (`meta-models/Muse-Glimmer-1.5-30B-GGUF` rev `916bf4e6`, 15.7 GB) on llama.cpp **1.2.0 (build 13368)**, upgraded from 1.1.1 today; the `muse-glimmer` arch is in-tree.
- **Smoke, 2026-12-19** (bare llama-server with retort's flags):
  - `n_ctx` 262144 loads. `/props`: temperature 1.0, top_p 0.95, top_k 64, min_p 0, repeat 1.0, the card's recommendation.
  - A native tool call parsed from the GGUF's own template.
  - temp 0 is byte-identical across two runs. `reasoning_effort` reaches the model (low: 259 reasoning chars, default: 1754). It is left unset, so runs use the template default, **xhigh**, which the card recommends for coding.
  - **Generation is ~17.7 tok/s**, about a third of Qwen4-A3B's 48.
  - **Hermes smoke via retort:** a python routine cell passed in 742 s (coverage 0.97), with 22 real tool calls (`terminal`, `write_file`, `patch`, …). Qwen4 took 267 s on the same cell, so Glimmer is ~2.8× slower end to end.
- **Hypothesis:** the speed decides it. At ~2.8× Qwen4's time, every cell Qwen4 needed more than ~21 min for (rust, clojure, c, swift, and the three it timed out on) will hit the 60-min wall. Expect about 6/13 (python, typescript, csharp, go, cpp, java), below Qwen4's 10/13, so phase B is likely skipped. A pass on any cell is still the first Meta-lineage result on the board.

## exp-117 — Muse Glimmer 1.5: a second run on five languages, then the grid at medium effort  — COMPLETE, 2026-12-21

`experiments/adrianco/experiment-117-muse-rep2-effort/` (`smoke/`, `rep2/`, `medium/`), driven one cell at a time by
`scripts/drive_exp117.py`, 2026-12-20 22:27 to 2026-12-21 04:48 PST (clear of the daily scan; no orphans). Same GGUF,
llama.cpp 1.2.0, serving flags and sampling as exp-116; **Hermes v1.0.8** (exp-116 ran v0.23.0).

**Result: 18/18 passed, 17 on the first attempt. Neither hypothesis about time held up.**

### Phase A — second run at the default effort (xhigh), Hermes 1.0.8

| language | exp-116 run 1 (Hermes 0.23) | exp-117 run 2 (Hermes 1.0.8) | turns 1 → 2 | peak context 1 → 2 |
|---|---|---|---|---|
| erlang | pass, 30.3 min | pass, 39.5 min | 81 → 105 | 74K → 84K |
| c | pass, 14.4 | pass, 16.6 | 25 → 18 | 35K → 31K |
| clojure | pass, 10.6 | pass, 16.6 | 29 → 53 | 32K → 45K |
| swift | pass, 21.5 | pass, 30.6 | 49 → 68 | 56K → 71K |
| elixir | pass, 20.4 | pass, 22.2 | 54 → 60 | 50K → 51K |
| **total** | **5/5, 97 min** | **5/5, 126 min (+29%)** | 238 → 304 | |

- Hypothesis (a), "the second run matches the first", holds for passes: 10/10 runs over the two reps, all inside the
  60-min wall, 0 compactions. Muse now has n=2 on these five cells.
- Every second run was slower (by 10-55%), mostly through more turns. With n=1 per Hermes version this cannot be split
  between Hermes 1.0.8 and run-to-run spread; the spread alone is that wide elsewhere in the data (Qwen4's C# averaged 17 min,
  yet one run took 47). **The routing consequence is concrete:** Muse's erlang mean is now 34.9 min, over the budgeted router's
  30-min limit, so **erlang stays on Haiku**. `retort-route route --task rest-api-crud --min-n 2 --max-minutes 30` gives
  the same 13 routes as before (Qwen4/Qwen4-MTP/80B on ten, Haiku on erlang, java, rust): Muse's n=2 cells tie on $0
  with Qwen4's better-replicated ones, and java and rust have only one Muse run. No re-run of the routed benchmark was
  needed: nothing it would do has changed.

### Phase B — 13 languages at `--reasoning-effort medium` (served as `Muse-Glimmer-1.5-30B-medium`)

| language | default (exp-116) | medium (exp-117) | turns default → medium |
|---|---|---|---|
| python | 14.7 min | 6.7 | 20 → 13 |
| go | 9.7 | 9.4 | 18 → 20 |
| typescript | 9.9 | 10.4 | 20 → 22 |
| c | 14.4 | 21.6 | 25 → 29 |
| clojure | 10.6 | 15.4 | 29 → 36 |
| cpp | 25.2 | 17.2 | 37 → 30 |
| csharp | 10.3 | 10.8 | 20 → 28 |
| elixir | 20.4 | 21.7 (second-try pass) | 54 → 45 |
| erlang | 30.3 | 26.6 | 81 → 55 |
| java | 12.2 | 16.0 | 26 → 26 |
| objc | 19.0 | 20.4 | 26 → 25 |
| rust | 10.4 | 10.8 | 25 → 25 |
| swift | 21.5 | 15.0 | 49 → 30 |
| **total** | **13/13, 209 min** | **13/13 (one second try), 202 min (-3%)** | 430 → 384 |

- Hypothesis (b), ">= 30% less time", is **refuted**. The grid took 3% less time. Against the same-Hermes default
  reruns (Phase A) the five shared languages took 100 min against 126 (-20%), but that baseline is itself n=1.
- Why so little: the probe halved the thinking per reply (2.35K vs 5.3K reasoning chars), but in the agent loop decode
  per server call went *up* (26 s mean vs 22 s), while calls went down 23% (354 vs 457). Medium wins big where the
  default had wandered (python, erlang, swift, cpp: fewer turns) and loses where it took extra turns (c, clojure,
  csharp, java). Peak context ran higher on several (c 46K vs 35K). The effect is inside the run-to-run spread.
- **elixir passed only on the self-repair attempt.** Attempt 1 (17 min, 32 calls, the agent reported 13 tests passing)
  scored test_coverage 0 at the gate, which zeroes every metric. On re-test the archived attempt-1 code passes 13/13
  `mix test` and today's scorers give test_coverage 1.0 and code_quality 1.0, so it looks like a transient tooling
  failure, not the model. A suspect: the agent left a Hermes background `mix run --no-halt` (its live smoke test), but
  a re-run with that process alive did not reproduce the failure. Kept as recorded (second try, half credit), not
  rescored. Its peak-context and prefill/decode figures cover the repair attempt only.
- Two `500 ... does not match the expected peg-native format` tool-call parse errors in the server log (python and
  erlang cells): llama.cpp rejected a malformed tool call, Hermes retried, both cells passed.
- Not featured: no pass or cost difference and a timing difference within the noise. Mapped in KNOWN_NONFEATURED.
  Provenance reports `rev=None` for the medium id, because the alias does not match the GGUF file name; the GGUF path in
  `_effective_stack.json`'s launch command is the same rev `916bf4e6`.

### Context telemetry (first experiment recorded with it live)

All 18 runs and the smoke have peak and mean context, compactions (all 0), server calls and the prefill/decode split.
Peak context ranged 24K (python, medium) to 84K (erlang run 2), about a third of the 262K window at most. Decode was
80% of wall time at the default (exp-116) and 77% at medium (understated: elixir's first attempt is missing), which is why halving the thinking per reply did not help: it saved
reasoning tokens per call but the calls themselves did not get shorter.

### Next

- Effort is not the lever for Muse's speed: generation speed is (dense 30B, 16 tok/s). The remaining options are a
  faster serving layer (MTP or a draft model, if Meta ships one), or nothing; Muse is already 18/18 inside the wall.
- Erlang needs a free model under 30 min mean to leave Haiku. Neither Muse (34.9) nor Qwen4 is there.

### The plan as written, 2026-12-20

**Intent.** exp-116 put Muse Glimmer 1.5 30B at 13/13 routine inside the 60-min wall, n=1. Two open questions:
(a) the time-limited router counts only cells with two runs, so the five slow languages need a second run before it
can route the routine grid to free models; (b) 80% of exp-116's model time was decode at the template default effort
(xhigh). Does less thinking cut the time without losing passes?

**Design.** Same GGUF (rev 916bf4e6), llama.cpp 1.2.0, serving flags, sampling (temp 1.0 / top_p 0.95 / top_k 64 /
min_p 0 / repeat 1.0) and ctx 262144 @ 0.9 as exp-116. **Hermes v0.23.0 -> v1.0.8** (run-latest rule; a major
version, so the smoke below is the gate). One cell at a time via `scripts/drive_exp117.py`, holding clear of the
~08:00 scan.
- **Phase A** (`rep2/`): erlang, c, clojure, swift, elixir at the default effort, n=1 each (rep 2 of exp-116's stack).
- **Phase B** (`medium/`): all 13 routine languages with `llama-server --reasoning-effort medium`, n=1, served under
  a distinct id `llamacpp/Muse-Glimmer-1.5-30B-medium` so it never pools into the featured default-effort stack
  (the MTP precedent).

**Hypotheses.** (a) the second run matches the first (5/5); a failure would mean exp-116's clean sweep was partly
luck. (b) medium cuts mean wall time by >= 30% (fewer generated tokens per reply) at the cost of at most one or two
hard-language passes (erlang, cpp, swift, the ones that took longest).

**Verify before the grid.** Smoke (`smoke/`, python, default effort) on Hermes 1.0.8: real tool calls, a pass,
provenance shows ctx 262144 / threshold 0.9 / sampling, the usage file and lcm/state stores still read (mean context,
compactions). Medium: a direct probe of the server with the flag shows far fewer reasoning characters than the
default (the exp-116 smoke saw low 259 vs default 1754).

**Smoke results (2026-12-20, before launch).** Hermes 1.0.8: python PASS in 724 s (exp-116: 884 s), 17 API calls,
requirement coverage 1.0, effective ctx 262144 / threshold 0.9 / the preset sampling in `_effective_stack.json`; the
usage file is the current convention (total = input + output); every context field recorded (peak 27.6K, mean 22.5K,
0 compactions read from lcm.db, prefill 75.5 s / decode 439.7 s). Medium probe (bare llama-server, same flags, one
IPv4-validator prompt at temp 0, x2): reasoning 5,576 / 5,125 chars and 1,809 / 1,615 completion tokens at the
default, 2,344 / 2,370 chars and 881 / 859 tokens at `--reasoning-effort medium` -- the flag takes effect, about half
the thinking. (The two temp-0 replies were not byte-identical this time; runs are at temp 1.0, so this does not bear
on the grid.)

## exp-118 — Muse Glimmer 1.5 on the hard task, four main languages, 240-min wall  — COMPLETE, 2026-12-21

`experiments/adrianco/experiment-118-muse-brazil-long/brazil/`, driven by `scripts/drive_exp118.py`,
2026-12-21 09:30-12:45 PST, one cell at a time, no orphans. Stack as exp-117 (Hermes v1.0.8).

**Result: python, go and typescript passed again on the first attempt. Rust crashed on a harness fault, so it says
nothing about the model.**

| language | exp-116 run 1 (Hermes 0.23) | exp-118 run 2 (Hermes 1.0.8) | turns 1 → 2 | peak context 1 → 2 |
|---|---|---|---|---|
| python | pass, 44.0 min | pass, 57.8 min | 43 → 54 | 91K → 99K |
| go | pass, 52.7 | pass, 34.2 | 48 → 35 | 96K → 62K |
| typescript | pass, 37.0 | pass, 30.1 | 54 → 43 | 78K → 65K |
| rust | — | **CRASH at 60.3 min (harness)** | 34 | 262K (the window) |

- Hypothesis held for the three: 6/6 over two runs, mean 41 min (30-58), all far inside even the old 150-min wall;
  no compactions. Unlike the routine reruns, these were not uniformly slower on Hermes 1.0.8 (go and typescript were
  faster). Muse is now hard-task n=2 on python/go/typescript, 1.00 each, in the routes as the \$0 candidate.
- **Rust: the agent's own edit tool flooded its context.** Hermes runs a post-write lint after every `patch` /
  `write_file`; for `.rs` that is `rustfmt --check FILE`, and its output goes back to the model **untruncated, with ANSI
  colour codes**. Muse's 964-line `src/query.rs` was not rustfmt-formatted, so every patch, however small (one
  10-line diff), returned the whole-file formatting diff: **65-78K characters per patch, eight times**. The prompt went
  46K → 98K → 152K → ... → 251K tokens in jumps of about 50K. Then **lcm never compacted** although the prompt sat
  above its 0.9 threshold (236K) for 14 calls, and the next request was 262,357 tokens against a 262,144 window:
  llama.cpp refused it and the run ended. Status `crashed` (retried on `--resume`); excluded from the featured stack
  in `optimal.py` like Qwen4's wall truncations.
  - The lint is not new in 1.0: v0.23.0 has the same `rustfmt --check` linter. It never mattered before because no
    local stack had run brazil in rust, and routine rust files are small. It has **no config switch**; it is skipped
    only when an LSP server handles `.rs` or the workspace is untrusted.
  - lcm failing to compact near the window is the second sighting (exp-114's local rung, harness-blog). The plugin is
    at `d2618c7` (2026-07-09); upstream has 422 newer commits, including threshold fixes. Its token estimate falls back
    to chars/4 because `tiktoken` is not installed in Hermes' venv.

### Does the local stack call home? (`scripts/netwatch.py`, every 2 s for the whole run)

| process | distinct sockets | to non-loopback addresses |
|---|---|---|
| llama-server (Muse) | 166 | **0** — listens on 127.0.0.1:8081 only |
| Hermes (agent + gateway) | 13 | **0** — loopback to the model server and its own gateway |
| agent's child commands | 3 | 3: `pip install` → 151.101.x.223 (Fastly, PyPI) ×2; `npm install` → 104.16.3.34 (Cloudflare, npm registry) |

- Cross-checked against every tool call in the four session logs: the only network command the model chose was
  `timeout 15 curl -I https://crates.io` (rust, a registry reachability check), which the 2-s sampler missed —
  the sampling limit, which is why the logs are the second half of the check. The `kaggle.com` URLs in tool arguments
  are dataset citations copied from TASK.md into READMEs, never fetched.
- Static: GGUF weights are data, and llama.cpp runs the chat template in a sandboxed Jinja with no I/O; llama.cpp has
  no telemetry. Hermes has an opt-in "shared metrics" uploader (`telemetry.shared_metrics.enabled/send`, both false
  by default and unset here; endpoint telemetry.nousresearch.com) and a passive update check (`updates.check`, on by
  default) — neither was seen in this run.
- **Conclusion: no component called its maker. The model can reach the network only through the agent's terminal,
  and every use of it here was a package registry.**

### Next

- Re-run rust after fixing the harness: options are (a) upgrade hermes-lcm to upstream and verify it compacts near the
  window; (b) stop the rustfmt flood (truncate lint output, or have the agent's workspace skip the per-file
  `rustfmt --check`, e.g. by enabling rust-analyzer as the LSP tier); (c) both. A smoke that forces a large tool output
  is the verification.

### The plan as written, 2026-12-21

**Intent (user, 2026-12-21: "try out muse on the brazil-bench task on the four main languages with a long timeout").**
exp-116 passed brazil python/go/typescript at n=1 (37-53 min, peak context 78-96K, no compactions) on Hermes 0.23.
Does it hold on a second run, and can it do rust, the fourth main language, which no local stack has passed on the
hard task?

**Design.** `experiments/adrianco/experiment-118-muse-brazil-long/brazil/`: exp-116's brazil arm with rust added and
the wall raised 150 -> **240 min** (stall 40 -> 60). Stack exactly as exp-117 (GGUF rev 916bf4e6, llama.cpp 1.2.0,
Hermes v1.0.8, card sampling, template-default effort xhigh, ctx 262144 @ 0.9). n=1 each, one cell at a time via
`scripts/drive_exp118.py` (holds clear of the ~08:00 scan). Stack verified by exp-117's smoke and 18 runs; no new
parameter. **Hypothesis:** python/go/typescript pass again in 35-70 min (slower than exp-116, as every exp-117 rerun
was); rust is the open question: Qwen4 never ran it on brazil locally; guess 50/50, and if it passes, 90+ min.

**Side measurement: does the local stack call out?** `scripts/netwatch.py` runs alongside and records every internet
socket held by llama-server, Hermes (and its gateway) and the agent's child commands, with first-seen time. Expected:
llama-server listens on 127.0.0.1 only and makes no outbound connection (GGUF weights are data; the chat template is
sandboxed Jinja with no I/O). Hermes: loopback to the model server, plus its passive update check (`updates.check`,
on by default); its "shared metrics" telemetry to telemetry.nousresearch.com is opt-in and off (`enabled`/`send`
false by default; not set in our config). Agent children: package registries (pip, npm, crates.io, Go proxy) and
anything the model chose to fetch, cross-checked against the session logs.


## exp-119 — Hermes context-overflow fix, then Muse Glimmer 1.5 on brazil rust — COMPLETE, 2026-12-23

**Result: PASS on the first try, 48.0 min, requirement coverage 1.0, $0.** Muse Glimmer 1.5 30B is the
**first local stack to pass brazil-bench in rust**, and the first to attempt it (master.db had no local
brazil rust run, and optimal.json's brazil rust route had `"local": null`). Brazil-bench on Muse is now 7/7:
python, go and typescript n=2 each, rust n=1.

| | exp-118 rust (crashed) | exp-119 rust |
|---|---|---|
| outcome | harness crash at 60.3 min (overflow) | PASS, 48.0 min |
| lcm | d2618c7, 32-message tail, no token cap | 6d5b946, 65K-token tail cap, dynamic leaf chunks |
| peak context | 262,357 (> 262,144) | 149,085 |
| compactions | 0 (14 no-ops) | 0 (threshold never reached) |
| calls | 34 | 61 (prefill 573 s, decode 2,233 s) |
| rustfmt lint diffs in tool results | 8, 65-78K chars each | 12, 181K chars in total, largest 59K |
| code | (none archived) | 1,427 lines of Rust |

Judge scores: code_quality 0.83, test_coverage 1.0, defect_rate 0.90, idiomatic 0.68, maintainability 0.35.

**The fix was not exercised.** The lint flood happened again: 12 `patch` results carried whole-file
`rustfmt --check` diffs. But this run finished before the context reached the 0.9 threshold (236K), so lcm
never had to compact. The smoke tests below are the evidence that the fix works; this run is evidence that
Muse can do the task. Because the lcm change only acts above the threshold, the stack this run measured is
equivalent to exp-116/118's, so the cell is pooled into the featured Muse stack.

**Routes.** Unbudgeted, the router now sends brazil rust to Muse ($0, n=1) instead of Claude Haiku 5.5 `low`
($0.36/run, n=6). The budgeted router (`--min-n 2 --max-minutes 90`) keeps Haiku, because Muse has n=1 on rust.
python and typescript stay on Muse, go on Qwen4.

**Correction to the plan.** The hypothesis said "Qwen4 and the 35B have both found brazil rust hard". Wrong:
no local stack had ever run brazil in rust (exp-118's own diagnosis said so).

**Netwatch.** llama-server: 62 sockets, all loopback. Agent children: `curl -sI https://crates.io/...` and
`cargo test` to the crates registry (Fastly). **New:** the Hermes *gateway* made one HTTPS connection at
startup to 76.76.21.22, a shared Vercel address. None of the 388 hostnames in Hermes' code or plugins
resolves to it. `portal.nousresearch.com` is a candidate: it sits on `cname.vercel-dns.com`, whose
addresses rotate in 76.76.21.x, and the agent log one second earlier reports "Nous Portal runtime
credentials unavailable". A second Hermes start, with a Python `getaddrinfo` hook, made **no** lookups,
so the connection is periodic, not per session. Unattributed: naming it needs the TLS hostname. Next time,
put the getaddrinfo hook on the driver's PYTHONPATH. The model server still makes no outbound connections.

**Harness changes kept** (`250f674f`):
- hermes-lcm 6d5b946; preset field `lcm:` -> `LCM_*` env, recorded in provenance;
- `_hermes_context_engine_problem` preflight: a Hermes run fails up front if lcm would not load;
- the lcm plugin commit is recorded in each run's `_effective_stack.json`;
- `~/.hermes/lcm.db*` are now mode 0600.

**Next.** A rust rep 2 would make the route budget-eligible (min-n 2). The fix itself is only proven at
smoke scale; the first real run that crosses the threshold should be checked for `LCM compaction #` lines.

### Plan as written (2026-12-23), with smoke results


**Why.** exp-118 rust crashed at 60 min. The context overflowed: eight `patch` results each carried a
65-78K-char `rustfmt --check` diff from Hermes' post-write lint. lcm sat above its 0.9 threshold for 14 calls
without compacting. **Cause:** lcm d2618c7 protects the newest `fresh_tail_count` = 32 messages, with
no token cap. All eight giant results were inside that tail, so nothing was eligible to compact.

**Fix (a harness change, recorded per preset in provenance):**
1. Upgrade hermes-lcm d2618c7 -> upstream 6d5b946. That version adds `LCM_FRESH_TAIL_MAX_TOKENS` and
   active-replay stubbing of oversized tool results.
2. New retort preset field `lcm: {...}`, exported as `LCM_<KEY>` env vars and recorded in provenance
   `preset_config.lcm`. For this run:
   - `fresh_tail_max_tokens: 65536`;
   - `large_output_externalization_enabled: true`;
   - `large_output_active_replay_stubbing_enabled: true`;
   - `large_output_active_replay_stub_threshold_tokens: 12000`;
   - added after the smoke: `dynamic_leaf_chunk_enabled: true`, `dynamic_leaf_chunk_max: 40000`, and
     Hermes `compression.context_total_ceiling_seconds: 3600`.
3. Hermes' rustfmt lint is left as is: no config switch exists, and patching the agent is out of scope.
   The lcm settings must contain it.

**Smoke before the run** (bare llama-server with exp-118 flags, Hermes direct):
- Make the agent produce several ~80K-char tool outputs.
- With stubbing on, the per-request prompt must not grow by about 20K tokens per output.
- At a low test threshold, compaction must fire with the tail cap, and must not fire without it
  (reproducing exp-118).

**Smoke results (2026-12-23, `~/.retort/work/smoke119`, four `python3 big.py N` calls of 80K chars each):**
- **The upgraded plugin did not load at first.** lcm 6d5b946 refuses an `lcm.db` with mode 0644. Hermes
  logged "Context engine 'lcm' not found", fell back to its built-in compressor, and ran on silently.
  The first two smoke cases therefore tested nothing. A sessions-only Hermes gateway also outlives a
  call and keeps the plugin state (and LCM_* env) of the call that spawned it. Fixed: `chmod 600 lcm.db*`;
  the smoke stops the gateway per case; retort now fails a Hermes run up front if lcm would not load
  (`_hermes_context_engine_problem`), and records the lcm plugin commit per run.
- The exp-118 cause is confirmed from its own log: "LCM compression no-op: raw backlog outside fresh
  tail is below leaf chunk threshold" at every attempt from 236,856 tokens to the overflow.
- **Tail cap works** (16K cap, threshold 0.15): compaction #1 took 7 messages to 3 (39.1K -> 15.8K tokens)
  in 405 s on Muse, and the agent still returned the right line.
- **Active-replay stubbing does nothing within one Hermes turn.** lcm ingests at session end or
  compaction, and a retort run is one turn. The real settings (0.9, 65K cap, stubbing at 12K) grew
  the prompt by 21K per output to 100K with no stub. It stays on but is not the bound.
- **Dynamic leaf chunks work** (chunk max 12K, same test): three compactions of 2 leaf passes each kept
  the prompt at about 32K; the first took 194 s (vs 405 s for one whole pass), the answer was right.
- Added for the run: `dynamic_leaf_chunk_enabled` (at most 40K per summary call) and Hermes
  `compression.context_total_ceiling_seconds: 3600` (default 600 s; a whole 170K backlog in one
  call would outlast it).

**Run:** exp-118's brazil config, rust only, n=1, 240-min wall, plus netwatch.

**Hypothesis:** the run completes without overflow. Muse passing rust is a coin flip: Qwen4 and the 35B
have both found brazil rust hard. A clean fail is still a valid result. A second overflow means the fix
did not work.

## exp-120 — Muse Glimmer 1.5 brazil replicas, four main languages  — COMPLETE, 2026-12-23

`experiments/adrianco/experiment-120-muse-brazil-reps/brazil/`, driven by `scripts/drive_exp120_121.py`,
2026-12-23 13:20-16:40 PST, one cell at a time, no orphans. Stack exactly exp-119's (GGUF 916bf4e6, llama.cpp 1.2.0,
Hermes v1.0.8, hermes-lcm 6d5b946 with the 65K fresh-tail cap, 40K dynamic chunks and the 3600 s compaction ceiling,
card sampling, effort xhigh by template default, ctx 262144 @ 0.9), wall 240 / stall 60. Judge on Claude Code 2.1.357.
Live check at the first cell: all 7 `LCM_*` variables in the agent and gateway, and "LCM plugin loaded" in Hermes'
log.

**Result: 4/4 passed on the first attempt.** Muse is now 3/3 on brazil in python, go, typescript and rust.

| language | run | min | turns | peak context | Mtok | code quality | idiomatic | maintainability |
|---|---|---|---|---|---|---|---|---|
| python | rep 3 | 41.2 | 54 | 99K | 3.6 | 0.83 | 0.70 | 0.63 |
| go | rep 3 | 56.6 | 66 | 110K | 4.8 | 1.00 | 0.60 | 0.56 |
| typescript | rep 3 | 36.5 | 47 | 75K | 2.5 | 0.73 | 0.72 | 0.63 |
| rust | rep 2 | 49.4 | 43 | 115K | 3.8 | 0.83 | 0.74 | 0.34 |

- **Hypothesis held** (4/4, 30-60 min). No compaction in any cell, so the lcm fix is still not exercised live: the
  largest context was rust's 115K, far below the 236K threshold.
- Decode dominates as before: 1,794-3,066 s of decode against 180-334 s of prefill per run.
- Rust maintainability stays low (0.34; exp-119 0.35), the same judge finding on both rust runs.
- **Netwatch:** llama-server 212 sockets, all loopback. The Hermes gateway made one HTTPS connection at startup, to
  216.150.1.193 (a Vercel range); see exp-121 for the pattern. Agent children: one `pip install` to PyPI (Fastly).

## exp-121 — Muse brazil rust rep 3, and four more languages  — COMPLETE, 2026-12-23

`experiments/adrianco/experiment-121-muse-brazil-morelang/brazil/`, the same driver straight after exp-120,
2026-12-23 16:40-21:18 PST. Same stack.

**Result: 5/5 passed, four on the first attempt and clojure on retort's second attempt**, including the four languages no
local stack had run on brazil before.

| language | run | min | turns | serving calls | peak context | code quality | idiomatic | maintainability |
|---|---|---|---|---|---|---|---|---|
| rust | rep 3 | 59.4 | 51 | 51 | 165K | 0.83 | 0.80 | 0.35 |
| java | rep 1 | 55.5 | 58 | 58 | 100K | 1.00 | 0.50 | 0.63 |
| csharp | rep 1 | 38.1 | 54 | 54 | 85K | 1.00 | 0.60 | 0.71 |
| clojure | rep 1, **2nd try** | 45.5 (26.3 + 19.2) | 92 | 37 (2nd try) | 70K | 0.90 | 0.82 | 0.80 |
| swift | rep 1 | 55.5 | 71 | 71 | 102K | 0.83 | 0.45 | 0.66 |

- **The hypothesis was too cautious.** I expected java and csharp to pass and swift and clojure to be coin flips.
  All four passed. Clojure is the hardest brazil language for the cloud models in master.db (39 completed of 54).
  Muse's first clojure attempt (26 min) scored 0.92: the judge found that **head-to-head miscounted W/L/D whenever
  the team played away** (R11), a genuine bug, confirmed on the spec gate's re-judge. Handed that finding
  (`FEEDBACK.md`), the second attempt fixed it in 19 min. Retort scores a second-try pass at half credit, so
  Muse's hard-task board figure is 0.97, not 1.00.
- **Muse on brazil is now 16/16 passed, 15 of them first time** (board credit 0.97): python, go, typescript and rust
  3/3 each (mean 48, 48, 35 and 52 min); java, csharp and swift 1/1 first try, clojure 1/1 on the second. Every run
  finished inside an hour, at \$0.
- Rust rep 3 reached 165K context, the largest of the nine but still below the 236K compaction threshold. Its 618 s
  of prefill is about double the others', consistent with the rustfmt lint diffs coming back (not counted).
- **Netwatch, and the gateway's outbound call identified (probably).** llama-server: 332 sockets, all loopback.
  The Hermes gateway made **five** outbound HTTPS connections here: four within 20 s of a cell's start
  and one 32 min into the clojure cell (six over the nine cells of exp-120 and exp-121), every one to a Vercel address: 76.76.21.123/.164/.241, 66.33.60.130, 216.150.1.1. Of the Nous hosts in
  Hermes' code, only **`portal.nousresearch.com`** is on Vercel (it resolves to 66.33.60.67 and 76.76.21.98, the same
  ranges); the others (hermes-agent, inference-api, telemetry, web-assets) are on Cloudflare 104.18.x. The likely
  caller is `hermes_cli/models.py: fetch_nous_recommended_models()`, an unauthenticated GET of the portal's public
  "recommended models" list with a disk cache, which would explain why it does not happen on every start. This is
  inferred from code and address ranges, not from a packet capture. No credentials are involved; the model server
  itself still makes no outbound connection. Agent children: Maven (java) to 104.18.19.12 (Cloudflare).

**Routes:** Muse brazil now has n≥2 in all four main languages, so the budgeted router (`--min-n 2`) can choose it;
see the regenerated optimal.json and GEN tables.

**Next:** the lcm fix has still never acted live (peak 165K). exp-122 (develop on plausibility, a much larger code
base) is the first run likely to cross the threshold.

## exp-123 — Claude 5.5 vs 5.6, a half-fraction of model × effort × language  — COMPLETE, 2026-12-23

`experiments/adrianco/experiment-123-claude56-fractional/rest-api-crud/`, 2026-12-23 21:30-23:47 PST (run before
exp-122 so that a 12-hour develop run would not straddle the ~08:06 daily scan). Claude Code 2.1.357, isolated runs,
judge Opus 4.8. Models `claude-opus-5-5`, `-5-6`, `claude-sonnet-5-5`, `-5-6`; effort low/medium/high/xhigh, pinned
on every row; python/go/typescript/rust. 32 runs = 1/2 of the 64-cell factorial: model × effort fully crossed, each
cell twice on two languages from two Latin squares (each cell got either python + typescript or go + rust), so every
model × language and effort × language pair also appears twice.

**Smoke (2026-12-23, before launch):** both 5.6 ids resolve to themselves (`modelUsage` keys `claude-opus-5-6`,
`claude-sonnet-5-6`), `costBasis: list`, and Opus 5.6's `total_cost_usd` reproduces list price from its usage to four
decimals (1h cache writes \$8/M, reads \$0.20/M, output \$20/M). **Effort reaches the model:** on a no-tool prime-sum
prompt, Opus 5.6 thought 356 / 545 / 1,422 tokens at low / xhigh / max, and Sonnet 5.6 420 / 1,148 / 1,601 (medium
was not monotone for Sonnet: 339). Two easier prompts moved much less (179 → 254), the exp-49 lesson that a weak
probe under-reads the dial.

**Result: 32/32 passed** (coverage 1.00 everywhere, as expected on the saturated task). **Every archive's
`modelUsage` names exactly the requested model**: no classifier fallback, and no second model.

| model | low | medium | high | xhigh | mean | mean min | mean tokens |
|---|---|---|---|---|---|---|---|
| Opus 5.5 | \$0.17 | \$0.39 | \$0.69 | \$1.66 | \$0.73 | 2.9 | 442K |
| **Opus 5.6** | \$0.38 | \$0.37 | \$0.46 | \$0.54 | **\$0.44** | 1.8 | 143K |
| Sonnet 5.5 | \$0.08 | \$0.10 | \$0.13 | \$0.55 | \$0.22 | 1.3 | 209K |
| Sonnet 5.6 | \$0.16 | \$0.14 | \$0.23 | \$0.38 | \$0.23 | 1.5 | 173K |

Each cell is n=2. Minutes per cell: Opus 5.5 0.6 / 1.5 / 2.7 / 6.8, Opus 5.6 1.4 / 2.1 / 1.6 / 2.1, Sonnet 5.5
0.4 / 0.5 / 0.8 / 3.5, Sonnet 5.6 0.9 / 0.8 / 1.2 / 3.2.

- **The 5.6 effort ladders are nearly flat.** Opus 5.6 costs \$0.37-0.54 from low to xhigh (1.5×); Opus 5.5 spans
  \$0.17-1.66 (9.8×). At xhigh 5.5 took 24-27 turns and 1.0-1.2M tokens; 5.6 took 8-10 turns and 0.2-0.27M.
  Sonnet: 5.6 spans 2.7×, 5.5 7×.
- **So "is 5.6 cheaper?" depends on the effort level.** At **low, both 5.6s cost about twice as much as 5.5**
  (Opus \$0.38 vs \$0.17, Sonnet \$0.16 vs \$0.08). From the archives: 5.6 at low finishes in 3-4 turns but writes about
  three times the output (Opus 10.5K vs 3.4-4.1K tokens) and twice the cache writes (19K vs 10K), so it does the
  job in fewer, bigger turns. At **xhigh, 5.6 is cheaper** (Opus 3.1×, Sonnet 1.4×). At **medium**, Opus's API
  default, the two Opus versions cost the same (\$0.37 vs \$0.39).
- **Hypotheses:** (1) Opus 5.6 cheaper than 5.5 at equal effort: **true at medium-xhigh, false at low** (the
  vendor's claim was at medium, where it holds only as a tie here). (2) Sonnet 5.6 ~10% dearer: **+6% averaged over
  the ladder**, but that average hides 2.1× dearer at low and 0.7× at xhigh. (3) Effort dominates the model
  effect: **true for 5.5, false for 5.6**, whose dial barely moves cost on this task.
- **Operating point unchanged.** The cheapest Claude cells are still the 5.5s at low: Sonnet 5.5 \$0.08, Opus 5.5
  \$0.17, and Haiku 5.5 (featured, not re-run) ~\$0.02. Nothing here changes a route. A user who runs Opus at
  xhigh, or leaves effort unset, gets 5.6 for the same or less.
- **Quality:** judge code-quality means are identical (0.83-0.84 for all four); Opus 5.6 maintainability 0.91 vs
  5.5's 0.81, n=8 each, within noise.
- **Language is not readable from this fraction.** go + rust averaged \$0.49 and python + typescript \$0.31, but the
  most expensive cell (Opus 5.5 xhigh) drew go + rust, so the language contrast is aliased with the
  model × effort interaction, the price of the half fraction. Rust and Go were not shown to be dearer.

**Candidates:** the 2026-12-22 Opus 5.6 and Sonnet 5.6 entries (prices, effort levels, fallback trap) were removed from
future-experiments.md's candidate list, now that both are measured.

**Board:** both 5.6 ids are recorded as measured, not featured (`KNOWN_NONFEATURED`). The exp-123 Opus 5.5 rows pool
into the featured Opus 5.5 stack as earlier ladder rows did (routine n 126 → 134).

**Next:** the capability question (5.6 vs 5.5 where pass-proportion still moves) needs the hard task or the
harder-than-brazil task (exp-73). On the hard task, run 5.6 at low and medium, since its flat ladder makes low a
poor default.

## exp-122 — metaharness develop on plausibility, Muse as the local rung  — COMPLETE, 2026-12-25 (rust stage invalid: the machine slept)

`experiments/adrianco/experiment-122-metaharness-develop-plausibility-muse/`. exp-114's three-stage develop on the
v0.1.0 plausibility-from-docs, with Muse Glimmer 1.5 30B (llama.cpp, the exp-119 stack) as the local rung, a
240-min wall, no priors (every stage starts at Muse), and R36 moved to the go stage. Plan: future-experiments.md,
2026-12-23. Ran 2026-12-24 08:38 → 2026-12-25 03:46 local, driven by `scripts/drive_exp122.sh`.

**The develop loop reported success ($1.62, 5 attempts), but the rust stage is not a valid measurement.** The
laptop lid was closed on battery from 08:15 to 22:52 local on 2026-12-24, and the Mac went into clamshell sleep (302
sleep / dark-wake cycles), which the long-running `caffeinate` (PreventUserIdleSystemSleep) does not prevent. The
rust stage ran entirely inside that window:

| stage | attempt | stack | result | cost | agent min | wall |
|---|---|---|---|---|---|---|
| rust | 1 | Muse (local) | died: "waiting for model response (1333.2s elapsed)", llama-server asleep | $0 | — | 31 min |
| rust | 2 | Haiku 5.5 `low` | tests did not run, 0/22 | $0.06 | 4.5 | ~2 h |
| rust | 3 | **Haiku 5.5 `medium`** | **22/22** | $1.56 | 95 | 11.7 h |
| go | 1 | **Muse (local)**, continuing rust attempt 3 | **4/4, first time** | $0 | 118 | 118 min |
| lean | 1 | **Muse (local)**, continuing go | **1/1, first time** | $0 | 123 | 123 min |

- **How it was found.** Haiku `medium`'s stream shows a 15-18-minute stall before each of its 163 `api_retry`
  events (error "unknown"), 7.2 h of gaps in all. Claude Code's `duration_ms` (5,670 s) uses a clock that stops
  while the machine sleeps, so the reported minutes looked normal and only the stream's `written_at` timestamps and
  `pmset -g log` showed the gap. The Muse failure is a harness failure, not a model result.
- **Go and Lean are valid.** Both ran after the lid opened, with no sleep events. **These are the first develop
  stages won by a local model:** in exp-114 Haiku won all three, and Qwen4 hit the 90-min wall on both of its
  attempts. Muse met go (R23-R25 + R36: native Go port, OTel processor, flood fixture) and Lean (R34) from Haiku's
  rust code. Whole-spec coverage after each stage was 0.63 and 0.65, as expected: no stage covers R26-R33.
- **Context engine:** no `LCM compaction` line in Hermes' logs, so the lcm fix was still not exercised.
- **Netwatch:** llama-server stayed on loopback. Hermes gateway → Vercel addresses three times (the known
  `portal.nousresearch.com` lookup); `hermes --version` (run by retort's provenance) → GitHub (172.182.252.137,
  185.199.111.133), most likely an update check; Hermes' package-manager worker `pm/worker.py` → Cloudflare
  (104.16.x, the npm registry's range); Lean's `elan show` → Cloudflare (release check). No credentials are known
  to go to any of them; not verified by packet capture.
- **Also found:** an idle bookstore server orphaned by exp-123 (`/tmp/smoke.db`, port 8765) ran through the whole
  of exp-122; killed. The 2026-12-18 to 12-23 power log has one other clamshell sleep (Dec 20 14:02-22:01) with no
  experiment running.
- **Fix:** exp-124 re-ran the rust stage with power guards (below), and the guards are now the pattern for long
  local runs: start only on AC, hold `caffeinate -s -i`, check `pmset -g log` for sleeps inside the run window.

## exp-124 — exp-122's rust stage again, awake  — COMPLETE, 2026-12-25

`experiments/adrianco/experiment-124-metaharness-develop-plausibility-muse-rust-awake/`. exp-122's develop.yaml cut to
the rust stage (R1-R22), fresh memory, no priors, Muse first, 240-min wall. `scripts/drive_exp124.sh`: AC power
required, `caffeinate -s -i` for the run, power-source monitor, post-run sleep check. Ran 2026-12-25 08:30 → 10:43
local on AC; **0 sleep events** in the window.

| attempt | stack | result | cost | minutes |
|---|---|---|---|---|
| 1 | Muse (local) | 20/22: R5 partial (no customer-load driver, observability path, controllers or diurnal load), R6 missing (scenarios hardcoded in Rust, not TOML files) | $0 | 99 |
| 2 | **Haiku 5.5 `low`**, repairing attempt 1 | **22/22** | $0.28 | 7 |

- **Result: the rust stage met for $0.28 in 2 attempts**, against $1.80 in exp-114 (Haiku `low` then a Qwen4
  timeout then Haiku `medium`). Muse did 20 of 22 requirements for free and Haiku `low` finished the job from the
  judge's two findings. Combined with exp-122's valid go and lean stages, the v0.1.0 docs are built through Lean
  for **$0.28 of cloud spend** (exp-114: $2.74).
- **Muse delegated.** It handed two sub-tasks to `delegate_task` sub-agents (47 and 23 minutes), the working method
  the prompt invites, and kept 20 calls and 21.7K output tokens for itself. Peak context in llama-server was 125K,
  under the 236K compaction point, so **lcm compaction was again not exercised**: delegation kept each context
  small.
- **Hand check** (outside the judge): `cargo test --workspace --release` on the final build passes all 54 tests,
  and `scenarios/` holds 11 TOML scenarios (one per sensor hazard plus clean and coordination).
- **Netwatch:** llama-server on loopback; Hermes gateway → Vercel once at startup, `hermes --version` → GitHub once;
  `cargo test` → 151.101.x (crates.io/Fastly) fetching dependencies.
- **Hypothesis** (Muse meets rust ~50/50 in 240 min): **not met, but close:** 20/22 in 99 min, well inside the wall.
- **Routes:** as with exp-109/114, the develop attempts stay out of master.db (each is judged on the whole spec but
  asked for one stage) and were not re-judged by `retort recover`. No optimal.json route changes; the stage routes
  published from exp-109 are unchanged.
- **Driver bug, harmless:** the power monitor compared "AC" with "AC Power" and logged one false "POWER CHANGE: AC
  Power" a minute in; fixed in the script (now starts from the measured source).
