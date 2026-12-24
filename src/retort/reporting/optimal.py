"""
Optimal-stack selection — generate the data-driven tables in optimal-blog.md
straight from master.db. Exposed as `retort report optimal`.

WHY THIS IS NOT A ONE-LINE "GROUP BY model":
master.db records each run's *scores* but not the full *stack/config* that produced
them. Two gaps in the data pipeline shape this whole script (run with --health to see
them reported against the live db):

  1. LOCAL RUNS HAVE A BLANK `model` COLUMN. The harness wrote `agent: hermes-local`
     into stack.json but no model, so 250+ local rows carry model=''. The only signal
     for *which* local model produced them is the experiment slug. See LOCAL_STACKS.

  2. THERE ARE NO SAMPLING / CONTEXT COLUMNS. temperature/top_p/top_k/repetition_penalty
     are absent, and max_context_tokens is null on all but one row. So "the qualified
     config" cannot be filtered from the data. The blog's headline numbers are best-
     config picks (e.g. local routine 0.83 is the tuned-sampling experiment-27 alone;
     the all-experiment 35B aggregate is 0.28, dragged down by early mis-configured
     runs). Which experiments represent each featured stack's qualified config is
     therefore CURATED HERE, in FEATURED_STACKS, until the pipeline records it.

Fix those two upstream (write model + sampling + context into every provenance.json and
re-ingest) and the curation below collapses into a plain group-by. Until then this module
is the source of truth for *which rows represent each stack*.

Usage:
    retort report optimal                       # print tables + health to stdout
    retort report optimal --health              # only the data-health report
    retort report optimal --write optimal-blog.md   # splice into GEN markers
"""
from __future__ import annotations

import datetime as _dt
import sqlite3
from pathlib import Path

# Repo root, from src/retort/reporting/optimal.py -> reporting -> retort -> src -> root.
REPO = Path(__file__).resolve().parents[3]
DB = REPO / "master.db"

ROUTINE_TASK = "rest-api-crud"
HARD_TASK = "brazil-soccer-mcp"

# Rows we never count toward a headline number: the self-repair second-attempt runs
# (experiment-21) are a different question than "does one unattended run pass".
#
# Nor do plugin prompt levels (exp-83 `atdd-skill`): they add a Claude Code plugin
# AND its MCP server to the agent, so they are a different stack than the bare model
# a board row names — and they ran 1.3-1.5x the clock for the same reliability.
BASE_FILTER = "coalesce(prompt,'') NOT IN ('repair', 'atdd-skill')"

# ---------------------------------------------------------------------------
# CURATION. Each featured stack declares a SQL predicate selecting the rows that
# represent it, and the reliability bar at which it counts as "usable" for the
# per-language table. THE BAR IS 1.00 FOR EVERY STACK, local and cloud alike —
# the metric is "the probability a single unattended run is completely correct",
# and a stack being free is already expressed in the cost column, not by lowering
# the standard it is measured against.
# ---------------------------------------------------------------------------
FEATURED_STACKS = [
    {
        # exp-100 (2026-12-05/06): Qwen4-35B-A3B on llama.cpp 1.1.1 (official ggml-org Q4_K_M), driven by
        # Hermes v0.23.0, Qwen's own thinking sampling (temp 1.0 / top_p 0.95 / top_k 20 / min_p 0),
        # verify_on_stop OFF, ctx 262144 @ 0.9. The FIRST local stack to clear all 13 routine languages
        # (n=1 each, every pass on the first attempt). Featured on the same n=1 footing as GPT-6.1 Terra.
        # SLOW on the niche languages (c/clojure/swift/elixir ~40-50 min, erlang 77 min): it needs a
        # >=120-min wall there. Runs the 60-min wall truncated (elixir/erlang/objc, two with passing code)
        # measured the cap, not the model, so killed_by_wall rows are excluded. NOT on oMLX 0.8.5: there
        # every Qwen4 failure was a serving-layer repetition loop (exp-100 oMLX arms).
        "name": "Qwen4-35B-A3B (local llama.cpp, $0)",
        "short": "Qwen4 35B local",
        "models": ["llamacpp/Qwen4-35B-A3B"],
        # The three 60-min-wall truncations (killed_by_wall=1 in master.db) are the only rows of the
        # 60-min llama.cpp arm that never reached the judge (requirement_coverage NULL). Selected by
        # columns every master.db schema has (test fixtures predate killed_by_wall and status).
        "where": ("model = 'llamacpp/Qwen4-35B-A3B' AND NOT (experiment LIKE "
                  "'%experiment-100-qwen4-35b-rest-api-crud-llamacpp' AND requirement_coverage IS NULL)"),
        "kind": "local",
        "pass_bar": 1.00,
        "cost_override": 0.0,
    },
    {
        # exp-103 (2026-12-07): the SAME stack plus MTP speculative decoding (official Q8_0 sidecar,
        # --spec-type draft-mtp, draft-n-max 3). MTP changes the output numerics, so it is its own stack
        # (served as Qwen4-35B-A3B-mtp), never pooled with the one above. n=2 on c/clojure/swift/elixir:
        # 21-25 min mean against 34-47 plain, all pass; erlang 1/2 (one 120-min timeout). Measured only
        # on those five + typescript. Listed AFTER the plain stack, so at equal $0 the router keeps the
        # plain stack unless a time budget (max_minutes) rules it out.
        "name": "Qwen4-35B-A3B + MTP (local llama.cpp, $0)",
        "short": "Qwen4 MTP local",
        "models": ["llamacpp/Qwen4-35B-A3B-mtp"],
        "where": "model = 'llamacpp/Qwen4-35B-A3B-mtp'",
        "kind": "local",
        "pass_bar": 1.00,
        "cost_override": 0.0,
    },
    {
        # exp-116 (2026-12-20): Meta's Muse Glimmer 1.5 30B (dense; first-party INT4 Q4_K GGUF rev
        # 916bf4e6) on llama.cpp 1.2.0, Hermes v0.23.0, the card's sampling (temp 1.0 / top_p 0.95 /
        # top_k 64 / min_p 0), reasoning_effort at the template default (xhigh), ctx 262144 @ 0.9.
        # 13/13 routine and 3/3 hard (python/go/ts), n=1, ALL inside the 60-min wall on the first
        # attempt -- the first local stack to do that (Qwen4 needed a 120-min wall for objc/erlang/
        # elixir). Generates at 15.9 tok/s (a third of Qwen4) and is 1.2-3.3x slower on the easy
        # languages, but takes half the turns on the hard ones. Featured on the same n=1 footing as
        # Qwen4; at equal $0 the router's tie-break (better-replicated cell) keeps Qwen4.
        # exp-117 (2026-12-21): rep 2 on erlang/c/clojure/swift/elixir (Hermes v1.0.8), 5/5, each 10-55%
        # slower than rep 1. The medium-effort arm is a separate id (KNOWN_NONFEATURED).
        "name": "Muse Glimmer 1.5 30B (local llama.cpp, $0)",
        "short": "Muse Glimmer local",
        "models": ["llamacpp/Muse-Glimmer-1.5-30B"],
        # exp-118 (2026-12-21): brazil python/go/typescript rep 2, 3/3 (30-58 min, 240-min wall). The rust
        # cell CRASHED on a harness fault, excluded here: Hermes' post-edit `rustfmt --check` lint returns the
        # whole-file formatting diff (~72K chars) on every patch, and lcm never compacted, so the request hit
        # 262,357 > 262,144 tokens. Not a model result (see past-experiments exp-118).
        # exp-119 (2026-12-23): the rust cell re-run after the fix (lcm 6d5b946, 65K fresh-tail token cap,
        # dynamic leaf chunks): PASS first try, 48.0 min. Peak context 149K, 0 compactions, so the fix was
        # not exercised and the stack is equivalent to the exp-116/118 one; pooled. Hard 4/4 (rust n=1).
        # exp-120/121 (2026-12-23/24): brazil reps -- python/go/ts rep 3, rust reps 2-3 -- and a first screen in
        # java/csharp/clojure/swift: 9/9 first try, 36-59 min, peak 165K, 0 compactions. Hard now 16/16
        # (four main languages n=3, the other four n=1).
        "where": ("model = 'llamacpp/Muse-Glimmer-1.5-30B' AND NOT (experiment LIKE "
                  "'%experiment-118-muse-brazil-long-brazil' AND language = 'rust' AND requirement_coverage IS NULL)"),
        "kind": "local",
        "pass_bar": 1.00,
        "cost_override": 0.0,
    },
    {
        # exp-74/75: 26/26 — all 13 languages on BOTH tasks, every cell 1.00, and
        # it earned the slot in one day. Listed first because it dominates Opus 5
        # on both axes that separate them: same perfect coverage, at roughly a
        # fifth of the hard-task cost and clock (python brazil $1.40/210 s against
        # Opus 5's $8.14/1121 s at the same low effort).
        #
        # THE HARD HALF IS n=1 PER LANGUAGE — a screen, not a pass-proportion.
        # It is featured on that basis deliberately: 13 hard-task observations is
        # in line with what the other featured cloud stacks carry in total, and
        # the routine half is n=3. Deepen before quoting a per-language hard
        # number as an estimate.
        #
        # OPERATING POINT: effort=low. exp-74 measured the full ladder and found
        # `max` costs 27x the money and 58x the clock for identical coverage.
        "name": "Claude Opus 5.5",
        "short": "Opus 5.5",
        "models": ["claude-opus-5-5"],
        "kind": "cloud",
        "pass_bar": 1.00,
    },
    {
        # exp-84/86: the cheapest Claude, featured 2026-10-18. 76/78 on the 13x2 grid at
        # effort=low, n=3 on BOTH halves (routine 38/39 — csharp 2/3; brazil 38/39 —
        # c 2/3), isolated, CLI 2.1.302. Routine $0.011-0.085 a run (8-30x below Opus
        # 5.5); brazil ~$0.33 a run (6-9x below), but long sessions cross Haiku's
        # 100K-prompt tier (5x), so its hard-task cost is not the routine price x 20.
        # OPERATING POINT: effort=low — exp-84 measured all six levels at 1.00; low is
        # the cheapest and among the fastest.
        "name": "Claude Haiku 5.5",
        "short": "Haiku 5.5",
        "models": ["claude-haiku-5-5"],
        "kind": "cloud",
        "pass_bar": 1.00,
    },
    {
        # exp-46: 26/26 — every one of the 13 languages on BOTH tasks, the only
        # model that clears the hard task everywhere. Listed first because it is
        # the broadest-coverage stack; the cheapest-qualifying logic still prefers
        # Fable 5 / 4.8 wherever they qualify, which is the point.
        "name": "Claude Opus 5",
        "short": "Opus 5",
        "models": ["claude-opus-5"],
        "kind": "cloud",
        "pass_bar": 1.00,
    },
    {
        "name": "Claude Fable 5",
        "short": "Fable 5",
        "models": ["claude-fable-5"],
        "kind": "cloud",
        "pass_bar": 1.00,
    },
    {
        # OpenAI's GPT-5.6 tiers, driven by `codex exec`. Priced onto the Claude
        # ladder rather than against it: Luna<->Sonnet, Terra<->Opus, Sol<->Fable.
        # Cost for these is COMPUTED at list price per token (retort.pricing) —
        # a ChatGPT subscription reports none, and recording $0 would have made
        # them win every cheapest-qualifying route on an unmeasured number.
        "name": "GPT-5.6 Terra (codex)",
        "short": "Terra",
        "models": ["gpt-5.6-terra"],
        "kind": "cloud",
        "pass_bar": 1.00,
    },
    {
        # exp-92/93 (2026-11-08): at LOW effort it passed all 13 routine languages
        # (n=1, deepened to n=3 on csharp/erlang/elixir/objc/swift) at ~$0.04-0.06 a
        # run, about 1/5 of 5.6 Terra. Two of its csharp passes and its python pass
        # came on the 2nd attempt because the first was zeroed by scorer bugs (#64,
        # #65), so they carry half credit under #53.
        "name": "GPT-6.1 Terra (codex, low)",
        "short": "Terra 6.1",
        "models": ["gpt-6.1-terra"],
        "kind": "cloud",
        "pass_bar": 1.00,
    },
    {
        # exp-98 (2026-11-22): at LOW effort via codex 0.171.0, 25/26 on the 13x2 grid
        # (n=1; routine csharp passed on the 2nd try, hard csharp failed -- no test
        # framework, #74). Featured because it is the cheapest 1.00 on the HARD task in
        # c ($0.52 vs Opus 5.5's $3.00) and elixir ($0.47 vs Haiku 5.5's $0.71), the same
        # n=1 footing GPT-6.1 Terra was featured on for routine c.
        "name": "GPT-6.2 Sol (codex, low)",
        "short": "Sol 6.2",
        "models": ["gpt-6.2-sol"],
        "kind": "cloud",
        "pass_bar": 1.00,
    },
    {
        "name": "GPT-5.6 Luna (codex)",
        "short": "Luna",
        "models": ["gpt-5.6-luna"],
        "kind": "cloud",
        "pass_bar": 1.00,
    },
    {
        "name": "Claude Sonnet 5",
        "short": "Sonnet 5",
        "models": ["sonnet-5"],
        "kind": "cloud",
        "pass_bar": 1.00,
    },
    {
        # opus-4.8 (exp-15) and claude-opus-4-8 (exp-4/5/6/8) are the same model,
        # logged under two names. The -fast serving variant is a different stack and
        # is deliberately excluded.
        "name": "Claude Opus 4.8",
        "short": "Opus 4.8",
        "models": ["claude-opus-4-8", "opus-4.8"],
        "kind": "cloud",
        "pass_bar": 1.00,
    },
    {
        "name": "Claude Opus 4.7",
        "short": "Opus 4.7",
        "models": ["claude-opus-4-7"],
        "kind": "cloud",
        "pass_bar": 1.00,
    },
    {
        # Local Qwen3.6-35B-A3B at the QUALIFIED config only. Routine numbers come from
        # the tuned-sampling experiments (27 sampling-ff, 28 rebaseline); hard numbers
        # from the brazil-35b experiments (25/26). Early local experiments (16-20 etc.)
        # ran at bad configs (temp=1.0, 64/128K, wrong playpen) and are excluded on
        # purpose -- including them would report 0.28, not the tuned 0.83. The
        # exp-35 (35B Rust at context_threshold 0.7) is a DIFFERENT stack (the featured 35B
        # is at the 0.35 default) so it is excluded -- see docs/past-experiments.md exp-35.
        #
        # The model clause is a POSITIVE match on the 35B's id. It used to be
        # "mlxlocal% AND NOT %Next%", i.e. "any local model except the 80B" -- which
        # silently adopted every NEW local model into the 35B's numbers. exp-47 landed
        # 15 gpt-oss-20b runs and they were counted as 35B, moving published per-language
        # figures (go 0.87->0.84, python 0.80->0.78, ts 0.33->0.38) before the extra rows
        # gave it away. Never enumerate local stacks by exclusion; match the model.
        # The two experiment LIKE clauses are now REDUNDANT but retained as a belt:
        # they existed because exp-25/26/27 had model IS NULL, which aggregate now
        # backfills from playpen.local_agents (2026-08-25), so the model clause
        # matches those rows on its own. An OR cannot double-count -- a row matched
        # twice is still one row.
        #
        # Recovering those models also CHANGED WHAT THIS STACK COUNTS. exp-18/19/20/21
        # are 35B experiments that matched neither LIKE clause and had no model, so
        # they were silently outside the featured 35B's published figures; they are
        # in now. That is the same class of bug as the exp-47 gpt-oss incident noted
        # above, in the opposite direction: under-counting by omission rather than
        # over-counting by exclusion.
        "name": "Qwen3.6-35B-A3B (local, $0)",
        "short": "Qwen 35B local",
        # Identification only (see the 80B entry); `where` selects the rows.
        "models": ["mlxlocal/Qwen3.6-35B-A3B"],
        "where": (
            "( experiment LIKE '%sampling%' "
            "OR model LIKE '%Qwen3.6-35B%' "
            "OR experiment LIKE '%brazil-35b%' ) "
            "AND experiment NOT LIKE '%experiment-35%' "
            # exp-66 is "sampling-rescues-4bit": it matches '%sampling%' but is
            # Qwen3-Coder-30B 4-bit, the arm that scores 0.10 and stalls in 80% of
            # runs. Left in, its 20 cells counted as the 35B and dragged the published
            # go column 0.75 -> 0.59 and python 0.70 -> 0.61 while inflating n.
            #
            # Exclude rows that NAME A DIFFERENT MODEL -- do not require the 35B name.
            # Older local rows carry a BLANK model and are attributed to this stack by
            # the experiment slug (see the module docstring and _local_row in the
            # tests); requiring model LIKE '%Qwen3.6-35B%' silently dropped all of
            # them and emptied the column. Blank/NULL stays in, a named non-35B is out.
            "AND (model LIKE '%Qwen3.6-35B%' OR model IS NULL OR model = '')"
        ),
        "kind": "local",
        # ONE BAR FOR EVERYONE. This was 0.50 for local stacks on the reasoning
        # that a $0 stack is worth a lower bar if you are watching it. That
        # contradicted this document's own definition of the metric — "the
        # probability a single UNATTENDED run comes out completely correct", where
        # "a single sub-1.0 run is a fail" — and it let a coin flip outrank a
        # perfect stack purely on price: python-on-hard-task recommended the local
        # 35B at 0.50. Being free is already represented, in the cost column.
        # Holding local to 1.00 did not remove local from the recommendations; it
        # switched routine python/go from the 35B (0.85/0.87) to the 80B (1.00),
        # still at $0. The double standard was hiding the better local stack.
        "pass_bar": 1.00,
        "cost_override": 0.0,  # local marginal cost is $0 regardless of logged value
        # Headline aggregate scoped to the languages this stack is RECOMMENDED for
        # (python/go). Rust (0.00) and TS (0.00) failed here and go to cloud; leaving
        # them in the aggregate would understate the stack on the work it's actually
        # for. The per-language matrix stays unscoped and shows those 0.00s in full.
        "routine_scope": ["python", "go"],
    },
    {
        # Qwen3-Coder-Next 80B at the RECOMMENDED lcm context_threshold 0.9 ("full context").
        # exp-38 is the clean full-9-language baseline at 0.9 (n=3/language, one experiment):
        #   routine  -> python 3/3, go 3/3, TYPESCRIPT 3/3 (all 1.00) -- TS is the unlock: it
        #               was 0.33 at ctx 0.35/0.7, and full context makes it reliable.
        #               rust 1/3 (rep2/rep3 are near-misses 0.92/0.83 -- their archived code
        #               compiles and tests pass 100%, they just miss 1-2 spec reqs; NOT stalls,
        #               confirmed via `retort diagnose`+`rescore`+`reevaluate`. Rust -> cloud.
        #               java/erlang 0/3 near-misses; clojure/csharp/elixir 0/3 GENUINE all-zeros
        #               (cannot produce working code). Niche languages -> cloud.
        #   hard     -> exp-39 (brazil at the SAME 0.9 config, 0/6) -- config-INVARIANT is now
        #               VERIFIED, not assumed: exp-31 was 0/6 at 0.7, exp-39 is 0/6 at 0.9, so
        #               full context doesn't crack the hard task (python best 11/12; go actually
        #               regressed via a stall -- the late-compaction downside on a non-finishing
        #               run). Hard column uses exp-39 for 0.9 config-purity (exp-38 ran no hard).
        # The 0.7 runs (exp-34/36/37, and exp-31 hard) proved the stall-fix and are the larger-n
        # evidence; they are the recommended-config PREDECESSOR and now live in the narrative,
        # not the featured numbers. 0.35 runs (exp-29/30/32/33) are the original stall-bound
        # baseline. See docs/past-experiments.md exp-38/39.
        "name": "Qwen3-Coder-Next 80B (local, $0, ctx 0.9)",
        "short": "Qwen 80B local",
        # `models` IDENTIFIES the stack for consumers of optimal.json (the metaharness
        # router executes a route by its model id); `where` still selects the rows.
        "models": ["mlxlocal/mlx-community--Qwen3-Coder-Next-4bit"],
        "where": (
            "( experiment LIKE '%experiment-38%' OR experiment LIKE '%experiment-39%' )"
        ),
        "kind": "local",
        # ONE BAR FOR EVERYONE. This was 0.50 for local stacks on the reasoning
        # that a $0 stack is worth a lower bar if you are watching it. That
        # contradicted this document's own definition of the metric — "the
        # probability a single UNATTENDED run comes out completely correct", where
        # "a single sub-1.0 run is a fail" — and it let a coin flip outrank a
        # perfect stack purely on price: python-on-hard-task recommended the local
        # 35B at 0.50. Being free is already represented, in the cost column.
        # Holding local to 1.00 did not remove local from the recommendations; it
        # switched routine python/go from the 35B (0.85/0.87) to the 80B (1.00),
        # still at $0. The double standard was hiding the better local stack.
        "pass_bar": 1.00,
        "cost_override": 0.0,
        # Headline aggregate scoped to the 80B's RECOMMENDED languages (python/go/ts,
        # each 3/3=1.00 at ctx 0.9). exp-38 also ran rust (1/3) and 5 niche languages
        # (0/3) that go to cloud; averaging them in would drag the decision-table number
        # to ~0.37 and wrongly rank the 80B below the 35B, which it beats on every shared
        # language. The per-language matrix stays unscoped and shows rust + the niche
        # 0.00s in full.
        "routine_scope": ["python", "go", "typescript"],
    },
    {
        # exp-88, featured 2026-10-19: the free stack for a 32 GB machine. ThinkingCap is
        # Qwen3.8-27B fine-tuned for ~37% shorter reasoning; the base model (exp-87) wrote
        # good code and never terminated. 4-bit DWQ, 21 GB, oMLX + Hermes v0.22.2 at
        # context_threshold 0.9. Routine n=3: python 3/3, go 3/3, typescript 3/3 -- one typescript
        # pass only on the self-repair second chance (half credit by aggregate's rule; this
        # report counts it as a pass). exp-89 added JAVA 3/3 (the 80B misses it -- first free
        # local stack to clear java) and rust 2/3 (one genuine runaway generation); the hard task
        # is out of reach at ~11 tok/s (still building at the 90-min wall).
        # report counts it as a pass). Listed AFTER the 80B so a $0 tie routes to the 80B,
        # the faster stack where it fits; this is the pick when the 80B (~45 GB) does not. 1.5-3.6x slower than the 80B, but the
        # 80B needs ~45 GB; against the 35B (same ~20 GB class) it is 1.00 vs 0.72/0.75.
        "name": "ThinkingCap-Qwen3.8-27B DWQ (local, $0, 21 GB)",
        "short": "ThinkingCap 27B local",
        "models": ["mlxlocal/bottlecapai--ThinkingCap-Qwen3.8-27B-MLX-4bit-DWQ"],
        "kind": "local",
        "pass_bar": 1.00,
        "cost_override": 0.0,
        "routine_scope": ["python", "go"],
    },
]

# Raw model strings we knowingly do NOT feature, so --health can tell "expected legacy"
# apart from "unmapped / new, investigate". Blank '' is the local-provenance bug.
KNOWN_NONFEATURED = {
    "": "local runs with blank model (provenance bug) — should now be EMPTY: "
        "aggregate recovers the model from playpen.local_agents.<agent>.model",
    # Recovered 2026-08-25 by models_from_agent_profiles(). These 251 rows were
    # blank because exp-16..exp-27 predate the model being written into
    # stack.json; their designs declared it in the agent profile all along.
    # Design-declared, per-agent — not inferred from the experiment slug.
    "lmlocal/qwen3-coder-30b": "Qwen3-Coder 30B via LM Studio (exp-16) — the "
        "context sweep that established context as the first-order lever "
        "(0.08 @64K -> 0.33 @128K); superseded by the MLX stacks",
    "qwen3-coder-30b": "Qwen3-Coder 30B, un-prefixed (exp-17, the first Hermes "
        "experiment) — same weights as lmlocal/qwen3-coder-30b, before the "
        "provider prefix was standardised",
    "lmlocal/llama3.2:3b": "Llama 3.2 3B (exp-12) — a single early smoke row",
    "mlxlocal/Qwen3-Coder-Next": "Qwen3-Coder-Next 80B, pre-4bit-suffix naming "
        "(exp-22/24) — the SAME weights later recorded as "
        "mlxlocal/mlx-community--Qwen3-Coder-Next-4bit; kept distinct because "
        "the id is what the run actually wrote, and silently merging two "
        "spellings is how a stack's n gets inflated",
    "gpt-6-luna": "GPT-6 Luna (exp-76/85): measured, not featured. Routine task now covers all 13 "
        "languages (exp-85, effort=low, isolated): 33/39, under a cent a run -- misses only in csharp, "
        "elixir, erlang, objc and swift. Not featured because it has no hard-task grid; Haiku 5.5 "
        "(featured) has the same base list price and clears 38/39 on the same routine grid. Do not "
        "merge with gpt-5.6-luna: the cheaper successor passes cells the predecessor fails.",
    "gpt-6-astra": "GPT-6 Astra (exp-72/73, released 2026-09-03): measured, not featured. "
        "Clears both tasks at low effort -- routine 1.00 on 4 languages, hard task 1.00 on "
        "python+go -- at ~3.2x less than Opus 5 but ~6x Terra. Not featured because coverage is "
        "thin against the 13x2 grid every featured stack carries, and because Terra already "
        "occupies the cheap-and-reliable cloud slot it would compete for. Revisit if it gets the "
        "full grid.",
    "llamacpp/Muse-Glimmer-1.5-30B-medium": "Muse Glimmer 1.5 30B at reasoning_effort MEDIUM (exp-117, "
        "llama-server --reasoning-effort medium; served under its own id so it never pools into the featured "
        "default-effort stack). 13/13 routine, n=1, Hermes v1.0.8, 202 min for the grid against 209 min at the "
        "default (exp-116, Hermes v0.23.0). Halves the thinking per reply in a probe, but more turns on some "
        "languages ate most of the saving; vs the same-Hermes default reruns (exp-117 rep2) it is ~20% faster "
        "on erlang/c/clojure/swift/elixir. Not featured: no pass or cost difference, timing within run-to-run noise.",
    "gpt-6.3-astra": "GPT-6.3 Astra (exp-115, released 2026-12-11, $8/$40, same list price as 6.2): "
        "measured at LOW effort via codex 0.179 on the full 13x2 grid, n=1, not featured. 24/26: "
        "routine 12/13 (mean $0.30, 109 s), hard task 12/13 (mean $0.76, 255 s). 9-13% cheaper than "
        "6.2 Astra per task at the same speed. Both misses are csharp: it tests with a console "
        "program wired into `dotnet test`, not xunit/NUnit/MSTest, so no tests are discovered "
        "(GENUINE; xunit was in the local NuGet cache). Supersedes 6.2 as the Astra row; not the "
        "cheapest 1.00 in any cell.",
    "mlxlocal/mlx-community--Qwen4-35B-A3B-4bit-text": "Qwen4-35B-A3B 4-bit on oMLX 0.8.5 (exp-100 "
        "oMLX arms): 3/13 completed, 10 crashed -- every failure a serving-layer repetition loop. "
        "Not featured; the same model on llama.cpp is (llamacpp/Qwen4-35B-A3B).",
    "gpt-6.2-astra": "GPT-6.2 Astra (exp-98, released 2026-11-17, $8/$40): measured at LOW effort "
        "via codex on the full 13x2 grid, n=1, not featured. Routine 13/13 (swift on the 2nd try), "
        "mean $0.32 and 98 s; hard task 12/13, mean $0.83 and 255 s -- the FASTEST hard-task stack "
        "measured at >=0.9 across all 13 languages (Opus 5.5 low 448 s, Haiku 5.5 472 s); "
        "1.1-4.1x faster and 1.3-5.2x cheaper than isolated Opus 5.5 low on all 16 matched cells (exp-79/83); 2.2-3.3x cheaper than GPT-6 Astra's isolated exp-82 runs on matched cells. Not featured: its one miss (csharp, no "
        "test framework, #74) keeps it below the 1.00 bar Opus 5.5 holds, and Haiku 5.5 is ~2.5x "
        "cheaper on the hard task. Feature it as the speed pick if a csharp re-run clears.",
    # The exp-64/67/68/69 quant ladder: four builds of ONE model, deliberately kept as
    # four distinct strings. Merging them would destroy the entire point of that work --
    # the whole finding is that plain 4-bit stalls in 80% of agent runs while 4bit-DWQ
    # stalls in 0% at identical bits and size. None is featured: the 30B tops out at 0.80
    # on routine python/go, below the 1.00 bar.
    "mlxlocal/mlx-community--Qwen3-Coder-30B-A3B-Instruct-4bit":
        "Qwen3-Coder-30B 4-bit (exp-64/66/69): the stall-pathology arm -- 0.10 pass, 80% of "
        "runs killed by the stall guard. Measured as a baseline, never a recommendation.",
    "mlxlocal/mlx-community--Qwen3-Coder-30B-A3B-Instruct-4bit-DWQ":
        "Qwen3-Coder-30B 4-bit DWQ (exp-68/69): same 4 bits and 16 GB as the above, 0 stalls "
        "in 20 runs, 0.80 pass. The recommended build FOR THIS MODEL (see the config note in "
        "optimal-blog), but the 30B itself is below the featured bar.",
    "mlxlocal/mlx-community--Qwen3-Coder-30B-A3B-Instruct-6bit":
        "Qwen3-Coder-30B 6-bit (exp-67): the middle rung, 0.40 pass, 1 stall in 10 -- "
        "superseded as advice by 4bit-DWQ, which is cheaper in memory and better.",
    "mlxlocal/mlx-community--Qwen3-Coder-30B-A3B-Instruct-8bit":
        "Qwen3-Coder-30B 8-bit (exp-64/67): 0.70 pass, 30 GB. Indistinguishable from 4bit-DWQ "
        "on pass rate at twice the memory, and shows prefill throttling on a 64 GB machine.",
    "claude-fable-5-1": "Fable 5.1 (exp-65, released 2026-09-01): measured, not yet "
        "featured. Deliberately NOT merged into claude-fable-5 — exp-65 measured 5.1 at "
        "1.74x the wall-clock and 2.19x the tokens of 5.0 on the one shared cell, so "
        "pooling them would corrupt the cost figures this document exists to report "
        "(same reasoning as the Qwen3-Coder-Next spellings below). Not featured yet "
        "because coverage is thin: 4 languages on rest-api-crud only, against the 13x2 "
        "grid every featured stack carries. Feature it once it has that coverage.",
    "claude-fable-5-2": "Fable 5.2 (exp-94/95/97, released 2026-11-09, $8/$40): measured at LOW "
        "effort on the full 13x2 grid, n=1, 26/26 first-try passes, not featured. Routine mean "
        "$0.94 and 108 s a run; brazil (exp-97) $4.10-6.88, mean $5.43 and 761 s a run -- about "
        "half Fable 5's $10.47 (which ran at default effort), but 1.3-2.7x Opus 5.5's isolated "
        "low-effort cost on every matched hard cell (exp-79, mean $2.86) for the same 1.00. "
        "Not featured because it is dominated: Opus 5.5 clears every hard cell cheaper, and "
        "Haiku 5.5 and the GPT Terras clear the routine cells for $0.04-0.26.",
    "claude-sonnet-5-5": "Sonnet 5.5 (exp-77/78, released 2026-09-28): measured, not featured. "
        "35/36 on the routine task across the effort ladder in python and go; isolated (exp-78) "
        "low is ~$0.10 a run. Not featured: 2 languages on 1 task, and Haiku 5.5 (featured) clears "
        "the same cells at 1.00 for ~9x less.",
    "claude-opus-5-6": "Opus 5.6 (exp-123, released 2026-12-21, same $4/$20 list as 5.5): measured, not "
        "featured. 8/8 routine (python/go/typescript/rust, effort low..xhigh, CLI 2.1.357, same day as fresh 5.5 "
        "runs). Its effort ladder is nearly FLAT: $0.37-0.54 a run low->xhigh (5.5: $0.17-1.66). So it is 2.2x "
        "DEARER than 5.5 at low ($0.38 vs $0.17: ~3x the output tokens in fewer turns) and 3.1x cheaper at xhigh; "
        "mean over the four levels $0.44 vs $0.73. Not featured: routine only, and Opus 5.5 at low is still the "
        "cheaper Opus operating point. Needs the hard task before it can replace 5.5.",
    "claude-sonnet-5-6": "Sonnet 5.6 (exp-123, released 2026-12-21, $2/$10 as 5.5): measured, not featured. "
        "8/8 routine across low..xhigh. Mean $0.23 vs 5.5's $0.22 (+6%, Anthropic says ~10%); 2.1x dearer "
        "than 5.5 at low ($0.16 vs $0.08), 0.7x at xhigh. Not featured: Haiku 5.5 clears the routine cells "
        "for ~$0.02.",
    "mlxlocal/mlx-community--Qwen3.8-27B-4bit": "Qwen3.8-27B dense 4-bit (exp-87): screened, not "
        "featured -- wrote complete, well-tested code then never declared itself done (60-min wall on "
        "python). Its shorter-trace fine-tune ThinkingCap (exp-88) is the build that terminates.",
    "llamacpp/Holo4-35B-A3B": "Holo4-35B-A3B (exp-91, H Company's agentic post-train of our 35B's base, "
        "official Q4_K_M GGUF on llama.cpp): fastest local stack measured (python 106-141 s, 1/3 "
        "the 80B's time) and python 3/3. exp-96 re-measure (llama.cpp 0.9.0, Hermes v0.23.0): go "
        "3/3 but two on the 2nd try (credit 0.67) -- first attempts miss one spec requirement "
        "(coverage 0.92), as exp-91's did, so go is a genuine near-miss. typescript 0/3 on the clean "
        "batch: hand-rolled test scripts no runner parses, and a jest script with no jest dependency "
        "(two earlier batches were voided by host and Node-mismatch faults, #70/#71).",
    "mlxlocal/devstral": "Devstral (exp-23): evaluated, not featured",
    "gpt-5.6-sol": "GPT-5.6 Sol (exp-58/59): evaluated, not featured",
    "opus": "legacy bare 'opus' (exp-1/2)",
    "sonnet": "legacy bare 'sonnet' (exp-1/2/13/14)",
    "sonnet-4.6": "superseded by Sonnet 5",
    "claude-opus-4-6": "superseded by Opus 4.7/4.8",
    "opus-4.8-fast": "Opus 4.8 fast serving variant (not featured)",
    "claude-opus-4-8-fast": "Opus 4.8 fast serving variant (not featured)",
    "mlxlocal/Qwen3.6-35B-A3B": "counted under the Qwen 35B local stack (slug/mlxlocal match)",
    "mlxlocal/mlx-community--Qwen3-Coder-Next-4bit": "counted under the Qwen 80B local stack (exp-29)",
    "mlxlocal/mlx-community--gpt-oss-20b-MXFP4-Q8":
        "gpt-oss-20b (exp-47): evaluated, deliberately NOT featured — go 3/3 at 95s "
        "(80B parity, 3.6x faster) but python 1/3, so it is the 'fast Go option', "
        "not a recommendable default. Revisit if a follow-up firms up Go at n>=5.",
}


#: What counts as a PASS, in SQL.
#:
#: A run must implement the whole checklist AND answer correctly. The second
#: clause was missing when the factual gate shipped, so `report optimal` — which
#: generates optimal-blog.md and optimal.json, this project's headline
#: recommendations — counted exp-57's three wrong-answer runs as passes. The gate
#: had already failed them in the run, in the DB status, and as a master.db
#: column; only the metric everyone actually reads still said "pass".
#:
#: `factual_accuracy IS NULL` passes deliberately. It is NULL for every run
#: predating the gate and for every task with no golden answers, so this does NOT
#: rebase history — a run can only lose its pass if its answers were actually
#: checked and found wrong.
PASS_SQL = ("requirement_coverage >= 1.0 "
            "AND (factual_accuracy IS NULL OR factual_accuracy >= 1.0)")

#: The same rule for a database that predates the column. An older master.db (or
#: a test fixture) has no `factual_accuracy` at all, and referencing a missing
#: column is an OperationalError, not a NULL — so probe the schema rather than
#: assume it.
PASS_SQL_NO_FACTUAL = "requirement_coverage >= 1.0"


def pass_sql(conn) -> str:
    """The PASS clause this database can actually evaluate."""
    try:
        cols = {r[1] for r in conn.execute("PRAGMA table_info(runs)")}
    except Exception:                                    # noqa: BLE001
        return PASS_SQL_NO_FACTUAL
    return PASS_SQL if "factual_accuracy" in cols else PASS_SQL_NO_FACTUAL


def pass_credit_sql(conn) -> str:
    """Per-run pass CREDIT for averaging into a pass-proportion: 1.0, 0.5 or 0.0.

    A pass that only arrived on the self-repair SECOND attempt counts HALF — the
    rule `aggregate` has always documented for `second_try`. Until 2026-10-19 this
    report averaged a plain 1/0 pass flag, so every board and routing cell holding
    a second-try pass overstated reliability (issue #53; found in exp-88, where
    ThinkingCap's typescript cell read 1.00 against the documented 0.83). The
    metric is "the probability a single UNATTENDED run is completely correct", and
    a run that needed the evaluator's critique to get there was not unattended.
    """
    try:
        cols = {r[1] for r in conn.execute("PRAGMA table_info(runs)")}
    except Exception:                                    # noqa: BLE001
        cols = set()
    half = ("CASE WHEN coalesce(second_try, 0) >= 1 THEN 0.5 ELSE 1.0 END"
            if "second_try" in cols else "1.0")
    return f"CASE WHEN {pass_sql(conn)} THEN {half} ELSE 0.0 END"


def q(conn, sql, params=()):
    return conn.execute(sql, params).fetchall()


def stack_where(s):
    """SQL predicate selecting a stack's rows: explicit `where`, else `model IN (...)`."""
    if "where" in s:
        return s["where"]
    lits = ",".join("'" + m.replace("'", "''") + "'" for m in s["models"])
    return f"model IN ({lits})"


def metrics(conn, where, task, language=None, languages=None):
    """n, pass-proportion, avg cost, avg seconds for a selection on one task.

    `language` restricts to a single language (used by the per-language matrix).
    `languages` (a list) restricts to a set — used by the leading-stacks table to
    scope a local stack's HEADLINE aggregate to the languages it is recommended for
    (`routine_scope`), so a full-suite experiment that also probed languages the
    stack can't do (and which you'd send to cloud) doesn't drag the decision-table
    number below a stack that was simply never tried on those hard languages. The
    per-language matrix stays UNSCOPED, so the raw per-language truth (incl. the
    niche 0.00s) is always visible for scrutiny.
    """
    clause = f"({where}) AND task = ? AND {BASE_FILTER}"
    params = [task]
    if language is not None:
        clause += " AND language = ?"
        params.append(language)
    if languages:
        placeholders = ",".join("?" for _ in languages)
        clause += f" AND language IN ({placeholders})"
        params.extend(languages)
    _CREDIT = pass_credit_sql(conn)
    # #57: a run the agent CLI priced at a non-list costBasis carries a fallback-rate
    # cost; leave it out of the cost average rather than let a wrong price in.
    try:
        _cols = {r[1] for r in conn.execute("PRAGMA table_info(runs)")}
    except Exception:                                    # noqa: BLE001
        _cols = set()
    _COST = ("CASE WHEN coalesce(cost_unverified, 0) = 0 THEN cost_usd END"
             if "cost_unverified" in _cols else "cost_usd")
    row = q(
        conn,
        f"""
        SELECT COUNT(*) AS n,
               AVG({_CREDIT}) AS pass,
               AVG({_COST}) AS cost,
               AVG(duration_seconds) AS sec
        FROM runs WHERE {clause}
        """,
        params,
    )[0]
    return {"n": row[0], "pass": row[1], "cost": row[2], "sec": row[3]}


def fmt_pass(m):
    return "—" if not m["n"] else f"{m['pass']:.2f}"


def fmt_cost(stack, m):
    if not m["n"]:
        return "—"
    if "cost_override" in stack:
        return f"${stack['cost_override']:.2f}"
    return f"${m['cost']:.2f}" if m["cost"] is not None else "—"


def fmt_sec(m):
    return "—" if not m["n"] or m["sec"] is None else f"{m['sec']:.0f} s"


# ---------------------------------------------------------------------------
# Table 1: leading stacks (reliability / cost / time, routine vs hard)
# ---------------------------------------------------------------------------
def leading_stacks_table(conn):
    lines = [
        "| Stack | Reliability (routine · hard) | Cost (routine · hard) | Time (routine · hard) |",
        "|---|---:|---:|---:|",
    ]
    for s in FEATURED_STACKS:
        r = metrics(conn, stack_where(s), ROUTINE_TASK, languages=s.get("routine_scope"))
        h = metrics(conn, stack_where(s), HARD_TASK)
        # Show the measured hard-task number when we have runs; only mark "n/q"
        # when a stack has genuinely never been run on the hard task. (Local
        # stacks used to be blanket-n/q; the 35B has brazil-35b runs and the 80B
        # has exp-31, so those now report real numbers — both poor, which is the
        # point: local models approach but don't reliably clear hard tasks.)
        hard_pass = fmt_pass(h)
        hard_cost = fmt_cost(s, h)
        hard_sec = fmt_sec(h)
        lines.append(
            f"| **{s['name']}** | {fmt_pass(r)} · {hard_pass} "
            f"| {fmt_cost(s, r)} · {hard_cost} "
            f"| {fmt_sec(r)} · {hard_sec} |"
        )
    return "\n".join(lines)


def routine_languages(conn):
    return [
        r[0]
        for r in q(
            conn,
            f"SELECT DISTINCT language FROM runs WHERE task = ? AND language IS NOT NULL "
            f"AND {BASE_FILTER} ORDER BY language",
            (ROUTINE_TASK,),
        )
    ]


# ---------------------------------------------------------------------------
# Table 2 (the centrepiece): per-language SUCCESS RATE matrix.
# A single cross-language aggregate is misleading -- it blends a stack's strong
# languages with its weak ones (e.g. local Qwen passes Python/Go but fails Rust,
# so its "overall" number is neither). Report the pass rate per (language, stack)
# instead, so a weak language can't hide inside a good average. Cells: pass (n).
# ---------------------------------------------------------------------------
def per_language_matrix(conn):
    langs = routine_languages(conn)
    header = "| Language | " + " | ".join(s["short"] for s in FEATURED_STACKS) + " |"
    sep = "|---|" + "".join("---:|" for _ in FEATURED_STACKS)
    lines = [header, sep]
    for lang in langs:
        cells = []
        for s in FEATURED_STACKS:
            m = metrics(conn, stack_where(s), ROUTINE_TASK, language=lang)
            cells.append("—" if not m["n"] else f"{m['pass']:.2f} ({m['n']})")
        lines.append(f"| **{lang}** | " + " | ".join(cells) + " |")
    return "\n".join(lines)


# ---------------------------------------------------------------------------
# Table 3: per-language routine — cheapest stack that clears its bar
# ---------------------------------------------------------------------------
def per_language_routing(conn, task=ROUTINE_TASK):
    """Per language, the CHEAPEST featured stack that clears its pass-bar on
    ``task`` — the measured routing decision. Returns a dict keyed by language:
    ``{lang: {"stack", "models", "cost", "pass", "n"} | None}`` (None = no
    qualifying stack in the db). This is the machine-readable form of the
    "cheapest qualifying" table — the data a router (metaharness) consumes to pick
    the cheapest model that maintains a high success rate for each language/task.
    """
    routing: dict[str, dict | None] = {}
    for lang in routine_languages(conn):
        candidates = []
        for s in FEATURED_STACKS:
            # A stack is (model × THINKING LEVEL), not a model alone. exp-49
            # measured `low` at ~25% less cost than the CLI default for an
            # identical 1.00 on the routine task, so collapsing over effort
            # would recommend a needlessly expensive operating point. Each
            # effort level a stack has actually been measured at competes
            # separately; `default` covers every run made before the factor
            # existed, which is most of the corpus.
            for eff in efforts_for(conn, s, task, lang):
                where = stack_where(s)
                if eff is not None:
                    # COALESCE, not `effort = 'default'`: "default" is this
                    # project's name for "no flag passed", which most of the
                    # corpus records as NULL. A bare equality would match none
                    # of those rows and silently empty the cell.
                    where = f"({where}) AND COALESCE(effort,'default') = '{eff}'"
                m = metrics(conn, where, task, language=lang)
                if m["n"] and m["pass"] >= s["pass_bar"]:
                    cost = s.get(
                        "cost_override", m["cost"] if m["cost"] is not None else 1e9
                    )
                    candidates.append((cost, s, m, eff))
        if not candidates:
            routing[lang] = None
            continue
        # Cheapest qualifying; ties broken toward the better-replicated cell so a
        # lucky n=1 outlier doesn't beat a well-measured alternative on noise.
        candidates.sort(key=lambda c: (c[0], -c[2]["n"]))

        def record(entry):
            cost, s, m, eff = entry
            return {
                "stack": s["name"],
                "models": list(s.get("models", [])),
                "effort": eff or "default",
                "cost": 0.0 if s.get("cost_override") == 0.0 else m["cost"],
                "pass": m["pass"],
                "n": m["n"],
                # mean wall-clock minutes for the cell, so a router can budget time
                # as well as dollars (exp-101: a $0 route that took 150 min).
                "minutes": round(m["sec"] / 60, 1) if m.get("sec") is not None else None,
                "kind": s.get("kind", "cloud"),
            }

        # LOCAL AND CLOUD ARE REPORTED SEPARATELY, not merged into one winner.
        #
        # A local stack costs $0 marginal, so "cheapest overall" is always local
        # wherever local qualifies — which hides the only number a reader without
        # that hardware can act on, and makes `effort` read "default" simply
        # because the local stack was never swept. The two are also not really
        # comparable: local is MACHINE-SPECIFIC (this is a 64 GB M5; a different
        # box gets different answers), while a cloud stack is reproducible by
        # anyone with an API key.
        #
        # So each cell reports the best of each kind. `local` may be null (no
        # local stack clears the bar) and so may `cloud`; null means "nothing
        # measured qualifies", never "untested".
        entry = {}
        for kind in ("cloud", "local"):
            pick = next((c for c in candidates if c[1].get("kind") == kind), None)
            entry[kind] = record(pick) if pick else None
        # EVERY stack@effort that clears its bar, cheapest first. `cloud`/`local` are the
        # cheapest of each kind; a router that also weighs evidence (n) or wall-clock needs
        # the alternatives, or it has nothing to fall back to when it rejects the cheapest.
        entry["candidates"] = [record(c) for c in candidates]
        routing[lang] = entry
    return routing


def _best(rec, kind="cloud"):
    """The chosen record of one kind from a routing cell, or None.

    Tolerates the older flat shape (a single winner per cell) so callers written
    against it keep working.
    """
    if not rec:
        return None
    if kind in rec or "cloud" in rec:
        return rec.get(kind)
    return rec  # legacy flat record


def efforts_for(conn, stack, task, language):
    """Thinking levels this stack has actually been MEASURED at for this cell.

    Returns every level the cell has runs at, INCLUDING when there is only one.

    It used to collapse a single-level cell to ``[None]``, on the reasoning that
    naming a level we never varied implies a comparison nobody made. That
    conflated two different things and published a wrong instruction: the
    *comparison* was not made, but the *operating point* is known, and the
    renderer turned ``None`` into the literal string "default" — which tells the
    reader to pass no ``--effort`` flag. For Opus 5.5 on the hard task every one
    of the 13 runs was ``low``, and the table said ``default``; exp-74 measured
    that stack's ``default`` at ~1.5x the cost of its ``low`` on the routine
    task, so the published cell was not merely imprecise, it routed readers to a
    dearer operating point than the one the numbers describe.

    A cell whose runs genuinely carry no effort value still reads "default",
    because that is what those runs did: pass no flag.
    """
    try:
        rows = q(
            conn,
            f"SELECT DISTINCT COALESCE(effort,'default') FROM runs "
            f"WHERE ({stack_where(stack)}) AND task = ? AND language = ? AND {BASE_FILTER}",
            (task, language),
        )
    except sqlite3.OperationalError:
        # No `effort` column (an older master.db, or a test fixture that predates
        # the factor) — behave exactly as before it existed.
        return [None]
    # Index rather than key: callers may or may not have set a row_factory.
    levels = sorted({r[0] for r in rows if r[0]})
    return levels or [None]


def model_board(conn):
    """Per-STACK summary on both tasks — the board at the top of model-blog.

    Generated from the same FEATURED_STACKS curation as everything else, so the
    published table and `optimal.json`'s `models` block are the same numbers by
    construction rather than by transcription. Before this existed the board was
    maintained by hand and drifted: it once showed Opus 4.8 at 1.00 on the hard
    task (a three-language subset) while the prose two screens down said 0.59.
    """
    rows = []
    for s in FEATURED_STACKS:
        # Scope a local stack's ROUTINE number to the languages it is actually
        # recommended for, exactly as the leading-stacks table does — otherwise
        # the same stack reports two different figures in the same repo. Without
        # this the 80B reads 0.37, because the average is dragged down by the
        # niche languages it cannot do and which you would send to cloud anyway.
        # The per-language matrix stays unscoped and shows those 0.00s in full.
        easy = metrics(conn, stack_where(s), ROUTINE_TASK,
                       languages=s.get("routine_scope"))
        hard = metrics(conn, stack_where(s), HARD_TASK)
        rows.append({
            "stack": s["name"],
            "short": s["short"],
            "kind": s["kind"],
            "routine": None if not easy["n"] else {
                "pass": round(easy["pass"], 2), "n": easy["n"],
                "cost": 0.0 if s.get("cost_override") == 0.0 else round(easy["cost"] or 0, 2),
            },
            "hard": None if not hard["n"] else {
                "pass": round(hard["pass"], 2), "n": hard["n"],
                "cost": 0.0 if s.get("cost_override") == 0.0 else round(hard["cost"] or 0, 2),
            },
        })
    return rows


def model_board_table(conn):
    lines = ["| Stack | Serving | Easy: pass | Easy: $ | Hard: pass | Hard: $ |",
             "|---|---|---:|---:|---:|---:|"]
    for r in model_board(conn):
        serving = "**local · $0**" if r["kind"] == "local" else "cloud"
        def cells(d):
            if not d:
                return ("*not run*", "—")
            v = f"{d['pass']:.2f} ({d['n']})"
            v = f"**{v}**" if d["pass"] >= 1.0 else v
            return (v, "$0" if d["cost"] == 0.0 else f"${d['cost']:.2f}")
        ep, ec = cells(r["routine"])
        hp, hc = cells(r["hard"])
        name = f"**{r['stack']}**" if r["kind"] == "local" else r["stack"]
        lines.append(f"| {name} | {serving} | {ep} | {ec} | {hp} | {hc} |")
    return "\n".join(lines)


def per_language_routing_table(conn):
    """Best CLOUD (model @ effort) and best LOCAL, per language, both task sizes.

    Cloud first because it is reproducible by anyone; local is reported beside it
    but is MACHINE-SPECIFIC (these numbers are a 64 GB M5) and $0 marginal, so
    merging the two into one "winner" would let $0 hide the only figure most
    readers can act on.
    """
    routine = per_language_routing(conn, ROUTINE_TASK)
    hard = per_language_routing(conn, HARD_TASK)
    langs = sorted(set(routine) | set(hard))
    lines = [
        "| Language | Routine → cloud | pass | $ | Routine → local | Hard → cloud | pass | $ |",
        "|---|---|---:|---:|---|---|---:|---:|",
    ]

    def short(r):
        if not r:
            return "—"
        s = r["stack"].replace("Claude ", "").replace(" (codex)", "")
        s = s.replace(" (local, $0)", "").replace(" (local, $0, ctx 0.9)", "")
        return f"{s} @ `{r['effort']}` <sub>n={r['n']}</sub>"

    def money(r):
        if not r:
            return "—"
        return "$0" if r["cost"] == 0.0 else f"${r['cost']:.2f}"

    def rate(r):
        if not r:
            return "—"
        v = f"{r['pass']:.2f}"
        return f"**{v}**" if r["pass"] < 1.0 else v

    for lang in langs:
        rc, rl = _best(routine.get(lang), "cloud"), _best(routine.get(lang), "local")
        hc = _best(hard.get(lang), "cloud")
        lines.append(
            f"| **{lang}** | {short(rc)} | {rate(rc)} | {money(rc)} | {short(rl)} "
            f"| {short(hc)} | {rate(hc)} | {money(hc)} |"
        )
    return "\n".join(lines)


def per_language_table(conn):
    routing = per_language_routing(conn)
    lines = [
        "| Language | Routine → cheapest qualifying stack | Reliability | n |",
        "|---|---|---:|---:|",
    ]
    for lang, rec in routing.items():
        c_, l_ = _best(rec, "cloud"), _best(rec, "local")
        # cheapest of whichever kinds qualify
        r = min((x for x in (c_, l_) if x), key=lambda x: x["cost"], default=None)
        if r is None:
            lines.append(f"| **{lang}** | *no qualifying stack in db* | — | — |")
            continue
        cost_str = "$0" if r["cost"] == 0.0 else f"${r['cost']:.2f}"
        lines.append(
            f"| **{lang}** | {r['stack']} ({cost_str}) | {r['pass']:.2f} | {r['n']} |"
        )
    return "\n".join(lines)


def routing_config(conn):
    """The full retort→metaharness routing table: per (task, language) the
    cheapest measured stack that maintains high success. A machine-readable feed
    so metaharness routes from Retort's OPTIMAL-BLOG results (measured) instead of
    hand-heuristics — and can be contributed back upstream. Shape:
    ``{"source": "retort optimal-blog", "objective": "min cost @ pass-bar",
       "routes": {task: {lang: {stack, models, cost, pass, n}}}}``.
    """
    routes = {}
    for task in (ROUTINE_TASK, HARD_TASK):
        routes[task] = per_language_routing(conn, task=task)
    # Stage routes learned by `retort metaharness develop` (e.g. Lean on plausibility-from-docs),
    # only where master.db has no whole-task route for that (task, language).
    from retort.reporting.develop_routes import develop_routes, merge
    learned = merge(routes, develop_routes(REPO / "experiments"))
    # STALENESS IS THE FAILURE MODE FOR THIS FILE, not wrongness. It is committed
    # to the repo for other tools to consume, so nothing errors when it goes out
    # of date -- it was found 7 weeks stale on 2026-09-24, still routing to a
    # board that predated Opus 5.5, Sonnet 5's hard number and two 35B
    # corrections. A consumer had no way to tell. These two fields give it one.
    generated_at = _dt.datetime.now(_dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    try:
        total_runs = q(conn, f"SELECT COUNT(*) FROM runs WHERE {BASE_FILTER}")[0][0]
    except sqlite3.OperationalError:
        total_runs = None
    return {
        "source": "retort report optimal (master.db)",
        "generated_at": generated_at,
        "master_db_runs": total_runs,
        "objective": "cheapest featured stack per language/task that clears its pass-bar",
        "notes": {
            "generated_at": (
                "UTC timestamp of this file's last regeneration, and the master.db "
                "run count behind it. Regenerate with `retort report optimal "
                "--routing-json optimal.json`. If this is old, the routes are too: "
                "nothing recomputes them automatically."
            ),
            "effort": (
                "The thinking level of the CHOSEN cell, and it is the level to "
                "actually pass. 'default' means those runs passed no effort flag. "
                "A cell measured at exactly one level now reports THAT level; it "
                "used to be flattened to 'default', which told the reader to pass "
                "no flag when the runs behind the number had used, say, 'low'. "
                "Where a stack HAS been swept across levels, each competes "
                "separately and the cheapest qualifying one is picked -- but a "
                "single level means 'this is what was measured', not 'this was "
                "compared and won'."
            ),
            "cheapest_cloud/cheapest_local": (
                "The best option of each kind, because 'cheapest overall' alone is "
                "not actionable: a local stack at $0 wins every cell it qualifies "
                "for, hiding the best answer for anyone who cannot run models "
                "locally. Either may be null if nothing of that kind clears the bar."
            ),
            "null": "No measured stack clears the bar for that cell. NOT 'untested'.",
            "scope/source": (
                "A cell with `scope` was LEARNED by `retort metaharness develop`: the first rung "
                "of a cheap-to-frontier climb that met ONE STAGE of the task (the requirement "
                "ids in `scope`), not a whole-task run. n=1, and it is listed only where no "
                "whole-task route exists. Added this time: "
                + (", ".join(learned) or "none") + "."
            ),
            "n": "Replicates behind pass and cost. Several cells are n=1; cost is a "
                 "point estimate with no error bar and the selection does not weight by n.",
            "cost": "List price per token for every metered stack (what Claude's CLI "
                    "reports and a Max plan does not bill; computed for codex, which "
                    "reports nothing). Local stacks are $0 marginal by override.",
        },
        "models": model_board(conn),
        "routes": routes,
    }


# ---------------------------------------------------------------------------
# Table 3: prompt / testing method — the prompt-factor sweep on the local models.
# The lever bites on a WEAK model (35B: ATDD tanks) and flattens to a no-op on a
# STRONG one (80B: every prompt passes) -- the same way it is a flat line on cloud.
# ---------------------------------------------------------------------------
def prompt_method_table(conn):
    def sweep(where):
        return {
            p: (n, pa)
            for p, n, pa in q(
                conn,
                f"SELECT prompt, COUNT(*), "
                f"AVG({pass_credit_sql(conn)}) "
                f"FROM runs WHERE {where} GROUP BY prompt",
            )
        }

    m35 = sweep("experiment LIKE '%hermes35b-prompts%'")   # exp-19, weak local model
    m80 = sweep("experiment LIKE '%prompts-80b%'")          # exp-32, strong local model
    if not m35 and not m80:
        return "*(no local prompt-sweep experiment found)*"
    lines = [
        "| Prompt | 35B pass | 80B pass |",
        "|---|---:|---:|",
    ]
    for p in ("neutral", "BDD", "TDD", "ATDD"):
        c35 = f"{m35[p][1]:.2f} (n={m35[p][0]})" if p in m35 else "—"
        c80 = f"{m80[p][1]:.2f} (n={m80[p][0]})" if p in m80 else "—"
        lines.append(f"| **{p}** | {c35} | {c80} |")
    return "\n".join(lines)


# ---------------------------------------------------------------------------
# Data-health report — answers "is it all in master.db, and is anything broken?"
# ---------------------------------------------------------------------------
def health_report(conn, repo_root: Path = REPO):
    out = ["## Data health\n"]

    # 1. missing config columns
    cols = {r[1] for r in q(conn, "PRAGMA table_info(runs)")}
    missing = [c for c in ("temperature", "top_p", "top_k", "repetition_penalty") if c not in cols]
    if missing:
        out.append(
            f"- ⚠️ **No sampling columns** ({', '.join(missing)}). The qualified config "
            f"cannot be verified from the db — it is curated in FEATURED_STACKS."
        )
    ctx_populated = q(conn, "SELECT COUNT(*) FROM runs WHERE coalesce(max_context_tokens,0) > 0")[0][0]
    total = q(conn, "SELECT COUNT(*) FROM runs")[0][0]
    out.append(f"- ⚠️ **max_context_tokens populated on {ctx_populated}/{total} rows** — cannot filter by context window.")

    # 2. blank-model local rows
    blank = q(
        conn,
        "SELECT COUNT(*), group_concat(DISTINCT experiment) FROM runs WHERE trim(coalesce(model,'')) = ''",
    )[0]
    if blank[0]:
        out.append(
            f"- ⚠️ **{blank[0]} rows have a blank model** (local provenance bug). "
            f"Attributed to stacks via experiment slug. Experiments: {blank[1]}"
        )

    # 3. unmapped / unexpected model strings
    featured_raw = set()
    for s in FEATURED_STACKS:
        featured_raw |= set(s.get("models", []))
    seen = {r[0] for r in q(conn, "SELECT DISTINCT coalesce(model,'') FROM runs")}
    unmapped = sorted(m for m in seen if m not in featured_raw and m not in KNOWN_NONFEATURED)
    if unmapped:
        out.append(f"- ⚠️ **Unmapped model strings** (new? investigate): {unmapped}")
    else:
        out.append("- ✅ Every model string is either featured or a known non-featured/legacy label.")

    # 4. experiment dirs on disk not present in the db
    db_exps = {r[0] for r in q(conn, "SELECT DISTINCT experiment FROM runs")}
    db_nums = {_expnum(e) for e in db_exps}
    experiments_dir = repo_root / "experiments"
    disk = sorted(
        p.name for p in experiments_dir.glob("*/experiment-*") if p.is_dir()
    ) if experiments_dir.exists() else []
    # A dir with no retort.db anywhere under it was never RUN -- exp-11 is a
    # design that was written and shelved (workspace.yaml + design CSVs, no
    # runs/), exp-51/52 are empty scaffolds. Reporting those as "missing from
    # master.db" reads as lost data and trains the reader to ignore this line.
    # The real defect is a dir that HAS results which never aggregated.
    def _has_results(name: str) -> bool:
        for parent in experiments_dir.glob(f"*/{name}"):
            if any(parent.rglob("retort.db")):
                return True
        return False

    # A `metaharness develop` experiment is kept out of master.db on purpose: its
    # attempts are stage-scoped but judged on the whole spec (see aggregate.py).
    # Its results reach optimal.json through develop.json instead.
    def _is_develop(name: str) -> bool:
        return any((p / "develop.json").exists() for p in experiments_dir.glob(f"*/{name}"))

    orphans = [d for d in disk if _expnum(d) not in db_nums]
    develop = sorted({d for d in orphans if _is_develop(d)})
    orphans = [d for d in orphans if d not in develop]
    unrun = sorted({d for d in orphans if not _has_results(d)})
    lost = sorted({d for d in orphans if _has_results(d)})
    if lost:
        out.append(f"- ⚠️ **Experiment dirs WITH results but NOT in master.db:** {lost} — re-run `retort aggregate`")
    if develop:
        out.append(f"- ℹ️ `metaharness develop` runs, stage-scoped so not in master.db by design "
                   f"(routes come from develop.json): {develop}")
    if unrun:
        out.append(f"- ℹ️ Never run (no retort.db, nothing to aggregate): {unrun}")
    if disk and not lost:
        out.append("- ✅ Every experiment directory with results appears in master.db.")

    return "\n".join(out)


def _expnum(slug: str):
    """experiment-16-qwen3coder-bookshop -> 16 (for matching dir<->db)."""
    parts = slug.split("-")
    for p in parts[1:]:
        if p.isdigit():
            return int(p)
    return None


def render_all(conn, repo_root: Path = REPO):
    return "\n\n".join(
        [
            "### Leading stacks\n\n" + leading_stacks_table(conn),
            "### Per-language success rate — pass (n)\n\n" + per_language_matrix(conn),
            "### Per language (routine) — cheapest qualifying\n\n" + per_language_table(conn),
            "### Prompt / testing method — local sweep\n\n" + prompt_method_table(conn),
            health_report(conn, repo_root),
        ]
    )


def splice(path: Path, conn) -> tuple[int, list[str]]:
    """Replace regions between <!-- GEN:<key> START/END --> markers with fresh
    tables. Returns ``(n_spliced, skipped_keys)`` — the caller decides how to
    report; nothing is printed here so this stays usable as a library call.
    """
    blocks = {
        "leading-stacks": leading_stacks_table(conn),
        "per-language-matrix": per_language_matrix(conn),
        "per-language": per_language_table(conn),
        "per-language-routing": per_language_routing_table(conn),
        "model-board": model_board_table(conn),
        "prompt-method": prompt_method_table(conn),
    }
    if "<!-- GEN:metaharness-cost START -->" in path.read_text():
        from retort.reporting.metaharness_cost import metaharness_cost_table
        blocks["metaharness-cost"] = metaharness_cost_table(conn)
    text = path.read_text()
    changed = 0
    skipped: list[str] = []
    for key, table in blocks.items():
        start = f"<!-- GEN:{key} START -->"
        end = f"<!-- GEN:{key} END -->"
        if start not in text or end not in text:
            skipped.append(key)
            continue
        pre, rest = text.split(start, 1)
        _, post = rest.split(end, 1)
        text = f"{pre}{start}\n{table}\n{end}{post}"
        changed += 1
    path.write_text(text)
    return changed, skipped


def open_db(db_path: str | Path = DB) -> sqlite3.Connection:
    return sqlite3.connect(str(db_path))
