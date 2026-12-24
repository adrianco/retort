# Evaluation: hermes-local · rust · Muse-Glimmer-1.5-30B (q4cpp) · neutral · rep 1

## Summary

- **Factors:** language=rust, model=llamacpp/Muse-Glimmer-1.5-30B, agent=hermes-local, stack=q4cpp, prompt=neutral
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned REQUIREMENTS.json)
- **Tests:** 14 passed / 0 failed / 0 skipped (14 effective) — from agent log + `test_coverage=1.0`
- **Build:** pass — `test_coverage=1.0` from retort.db/scores.json (build + all tests ran)
- **Lint:** pass — `code_quality=0.8333` from scores.json; agent reports "no warnings"
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 2 info)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | MCP server exposing tools/handlers | ✓ implemented | `src/mcp.rs:handle_request` + `tools_list` (10 tools); entrypoint `src/main.rs:mcp::run` |
| R2 | Loads/uses data/kaggle/ datasets | ✓ implemented | `src/data.rs:Store::load` reads all 6 CSVs; test asserts exact row counts (`tests/integration.rs:14`) |
| R3 | Match query by team (home/away/either) | ✓ implemented | `src/query.rs:match_involves` + `search_matches` (team filter) |
| R4 | Filter by date range and/or season | ✓ implemented | `src/query.rs:MatchQuery` season/date_from/date_to applied in `search_matches:55-69` |
| R5 | Filter by competition | ✓ implemented | `src/data.rs:competition_matches` spans Brasileirão/Copa do Brasil/Libertadores; test `search_matches_by_team_season_and_competition` |
| R6 | Team W/L/D + goals for/against | ✓ implemented | `src/query.rs:team_stats` → `TeamStats` with home/away split; test `team_stats_2019_counts_and_home_split` |
| R7 | Player search by name | ✓ implemented | `src/query.rs:search_players` name filter; test asserts Neymar Jr / Overall 92 |
| R8 | Players by nationality/club with ratings | ✓ implemented | `search_players` nationality/club filters; `Player.overall` returned; test `player_search_by_name_nationality_and_club` |
| R9 | Season standings computed from matches | ✓ implemented | `src/query.rs:standings` + `all_team_stats_from`; test `standings_2019_flamengo_champions` (90 pts) |
| R10 | Aggregate stats (avg goals, home vs away, biggest wins) | ✓ implemented | `competition_stats` (avg_goals/home/away) + `biggest_wins`; test `competition_stats_and_biggest_wins_are_sane` |
| R11 | Head-to-head between two teams | ✓ implemented | `src/query.rs:head_to_head`; test `head_to_head_flamengo_fluminense` |
| R12 | Automated tests covering queries | ✓ implemented | `tests/integration.rs` 14 tests incl. MCP round-trip; `test_coverage=1.0` |

No `P*` prompt requirements: a pinned `REQUIREMENTS.json` exists, so it is the complete and only checklist (prompt factor = neutral, not extracted).

## Build & Test

Not re-run — stored mechanical scores read from `scores.json` / `retort.db` per skill policy.

```text
scores.json: {"test_coverage": 1.0, "code_quality": 0.8333, "defect_rate": 0.9448,
              "maintainability": 0.3546, "idiomatic": 0.8, "token_efficiency": 0.0089}
test_coverage=1.0  ⇒  cargo build + cargo test succeeded, all tests executed
```

```text
agent log (_agent_stdout.log):
  cargo test: 14 passed, 0 failed, no warnings
  release binary smoke-tested over stdio: initialize + natural_language_query
  ("Who won the 2019 Brasileirao?") → Flamengo, 90 pts
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (src + tests, .rs) | 3,022 |
| Source modules | 7 (+1 test file) |
| Files (excl. target/.git/data) | 24 |
| Dependencies (external crates) | 0 |
| Tests total | 14 |
| Tests effective | 14 |
| Skip ratio | 0% |
| test_coverage | 1.0 |
| code_quality | 0.833 |
| maintainability | 0.355 |

## Findings

Top findings (full list in `findings.jsonl`) — no critical/high/medium:

1. [low] query.rs is large (926 lines), driving the low maintainability score
2. [info] Natural-language query tool beyond the 12 required capabilities
3. [info] De-duplicates fixtures repeated across overlapping Brasileirão source files

## Reproduce

```bash
cd "experiments/adrianco/experiment-121-muse-brazil-morelang/brazil/runs/agent=hermes-local_language=rust_model=llamacpp/Muse-Glimmer-1.5-30B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                                   # stored mechanical scores (do not re-run build/test)
cat ../../../../REQUIREMENTS.json                 # pinned 12-requirement checklist
grep -rnE "#\[test\]" tests src --include="*.rs"  # 14 tests
grep -rnE "#\[ignore\]" . --include="*.rs"        # 0 skips
# Fresh verification (optional): cargo test   (loads data/kaggle/, ~24k matches)
```
