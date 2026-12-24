# Evaluation: hermes-local · rust · Muse-Glimmer-1.5-30B · q4cpp · rep 1

## Summary

- **Factors:** language=rust, agent=hermes-local, model=llamacpp/Muse-Glimmer-1.5-30B, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing
- **Tests:** 14 passed / 0 failed / 0 skipped (14 effective) — from test_coverage=1.0 in scores.json/retort.db
- **Build:** pass — not re-run (test_coverage=1.0 ⇒ build + all tests passed; scores.json)
- **Lint:** pass — code_quality=0.833 (scores.json); clippy reported style-only warnings per agent log
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 2 info)

## Requirements

Checklist pinned from `brazil/REQUIREMENTS.json` (constant denominator = 12).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | MCP server exposing tools/handlers | ✓ implemented | `src/main.rs:306 handle` (initialize/ping/tools/list/tools/call), `tools_list` registers 11 tools |
| R2 | Loads datasets in data/kaggle | ✓ implemented | `src/lib.rs:315 load_dir` reads all 6 CSVs; `data/kaggle/` present; test `given_real_datasets...` asserts exact row counts |
| R3 | Match query by team (home/away/either) | ✓ implemented | `src/lib.rs:571 find_matches` with team + `home_only`/`away_only` |
| R4 | Filter by date range and/or season | ✓ implemented | `find_matches` `date_from`/`date_to`/`season` (src/lib.rs:605-619); test `given_date_range...` |
| R5 | Filter by competition | ✓ implemented | `competition_key` filter (src/lib.rs:600); competitions Brasileirao/Copa do Brasil/Libertadores |
| R6 | Team W/L/D + goals for/against | ✓ implemented | `src/lib.rs:683 team_stats`; test `given_season_filter...` |
| R7 | Player search by name | ✓ implemented | `src/lib.rs:813 search_players` name filter; test `given_players...` (name) |
| R8 | Players by nationality/club with ratings | ✓ implemented | `search_players` nationality/club/min_overall; `Player.overall`; test `given_real_players_when_top_brazilian...` |
| R9 | Season standings from match results | ✓ implemented | `src/lib.rs:763 standings` computed + deduped; test `given_real_data_when_standings_2019_then_flamengo_first` |
| R10 | Aggregate stats | ✓ implemented | `src/lib.rs:880 averages` (goals/match, home-win, draw) + `biggest_wins` |
| R11 | Head-to-head between two teams | ✓ implemented | `src/lib.rs:632 head_to_head`; test `given_data_loaded_when_searching_two_teams...` |
| R12 | Automated tests covering queries | ✓ implemented | `tests/bdd.rs` 11 BDD tests + 3 unit; test_coverage=1.0 (14 passed) |

No prompt-factor requirements: `prompt=neutral`. Per the eval skill, prompt-factor instructions are extracted only when they add checkable asks; `brazil/prompts/neutral.md` is the neutral baseline, so no `P*` requirements apply.

## Build & Test

Not re-run — stored mechanical scores used per the evaluate-run skill (scores.json present from the inline gate):

```text
scores.json
  test_coverage = 1.0   -> build + all tests passed
  code_quality  = 0.8333
  defect_rate   = 0.8922 -> build+test succeeded
  idiomatic     = 0.74
  maintainability = 0.3398
  token_efficiency = 0.0124
```

```text
agent-reported: cargo test -> 14 passed (3 unit + 11 BDD, fixtures + real data)
  2019 Brasileirão: Flamengo 90 pts (28W-6D-4L), Santos 74, Palmeiras 74
  Fla-Flu H2H = 46 matches; all 6 files load with exact row counts
Skip/ignore markers (#[ignore]): 0 found
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source, incl. tests) | 2,500 (src 2,276 + tests 224) |
| Files (excl. target/data/.git) | 22 |
| Dependencies (external crates) | 0 (hand-rolled CSV + JSON) |
| Tests total | 14 |
| Tests effective | 14 |
| Skip ratio | 0% |
| Build duration | not re-run (gate used) |

## Findings

Top findings (full list in `findings.jsonl`):

1. [low] Redundant duplicate condition in `ask()` competition detection — `src/lib.rs:968`
2. [info] Statistical analysis exceeds R10 minimum (biggest_wins + averages)
3. [info] Natural-language `ask` router beyond spec requirements

No critical, high, or medium findings. This is a clean, complete pass of the brazil task in Rust.

## Reproduce

```bash
cd experiments/adrianco/experiment-120-muse-brazil-reps/brazil/runs/agent=hermes-local_language=rust_model=llamacpp/Muse-Glimmer-1.5-30B_prompt=neutral_stack=q4cpp/rep1
cat scores.json                     # stored mechanical scores (build/test/lint)
grep -rnE "#\[ignore\]" . --include="*.rs"   # 0 skipped tests
# toolchain re-run (optional, NOT required — gate already scored this run):
#   cargo test        # 14 passed
```
