# Evaluation: agent=claude-code effort=low language=erlang model=claude-haiku-5-5 prompt=neutral stack=none · rep 1

## Summary

- **Factors:** language=erlang, model=claude-haiku-5-5, agent=claude-code, effort=low, prompt=neutral, stack=none
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list `REQUIREMENTS.json`, R1–R12)
- **Tests:** all passed / 0 failed / 0 skipped (test_coverage=1.0 ⇒ build + all EUnit tests ran green)
- **Build:** pass — from `scores.json` (`test_coverage=1.0`, `defect_rate=1.0`); compiled under `warnings_as_errors`
- **Lint:** pass — `code_quality=1.0` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info — all beyond-spec enhancements)

Scores read from `{run_dir}/scores.json` (inline gate output): `code_quality=1.0, test_coverage=1.0, defect_rate=1.0, maintainability=0.645, idiomatic=0.75, token_efficiency=0.0`. No build/test/lint re-run.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | MCP server exposing tools/handlers | ✓ implemented | `src/brazil_soccer_mcp.erl:42` handle_line — JSON-RPC 2.0 initialize/ping/tools/list/tools/call |
| R2 | Loads/uses data/kaggle datasets | ✓ implemented | `src/brazil_soccer_data.erl:39` sources/0 reads 6 CSVs via `brazil_soccer_csv:read_maps/1` |
| R3 | Match query by team (home/away/either) | ✓ implemented | `src/brazil_soccer_query.erl:285` plays/3 + venue; tool `find_matches` |
| R4 | Filter by date range and/or season | ✓ implemented | `src/brazil_soccer_query.erl:157` date_opt, `:283` not_before/not_after, season filter |
| R5 | Filter by competition (Brasileirao/Copa/Libertadores) | ✓ implemented | `src/brazil_soccer_data.erl:57-72` maps 3 competitions; `query.erl:143` competition_opt |
| R6 | Team W/L/D record + goals for/against | ✓ implemented | `src/brazil_soccer_query.erl:38` team_record, `:312` stats/2 |
| R7 | Player search by name | ✓ implemented | `src/brazil_soccer_query.erl:90` search_players name via `contains/2` |
| R8 | Players by nationality/club with ratings | ✓ implemented | `src/brazil_soccer_query.erl:97-102` nationality/club/min_overall filters; `tools.erl:251` player_line shows overall |
| R9 | Season standings computed from matches | ✓ implemented | `src/brazil_soccer_query.erl:50` standings, `:334` table_row (3·W+D), `:346` standing_order |
| R10 | Aggregate stats (avg goals, home vs away, biggest wins) | ✓ implemented | `src/brazil_soccer_query.erl:66` stats_summary |
| R11 | Head-to-head between two teams | ✓ implemented | `src/brazil_soccer_query.erl:27` head_to_head |
| R12 | Automated tests covering the queries | ✓ implemented | `test/brazil_soccer_api_tests.erl` (match/team/competition/player/stats/protocol) + names/csv tests; test_coverage=1.0 |

Prompt factor `neutral` adds no checkable requirement beyond "include tests" (covered by R12).

## Build & Test

Build and tests were not re-run — stored scores were used per the skill (compiled/EUnit re-run is the slowest, duplicative step).

```text
scores.json: test_coverage=1.0  defect_rate=1.0  code_quality=1.0
=> rebar3 compile (warnings_as_errors) + eunit passed when scored.
```

```text
Test modules (static read):
  brazil_soccer_api_tests.erl  — api_test_/0 setup fixture, ~22 BDD scenarios across 6 features
  brazil_soccer_names_tests.erl — 7 unit tests
  brazil_soccer_csv_tests.erl   — 4 unit tests
Skipped/disabled tests: 0 (grep hit "skipped" is a test-description string, not a marker)
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only, src+include) | ~1181 |
| Lines of code (tests) | 274 |
| Files (src+test+include, excl. data/build) | 11 |
| Dependencies (external, rebar.config `deps`) | 0 (pure OTP: `json`, `persistent_term`) |
| Test modules | 3 |
| Test scenarios (approx) | ~33 |
| Skipped tests | 0 |
| Skip ratio | 0% |
| Build duration | not re-run (stored scores) |

## Findings

All findings are `info`-level enhancements (no deductions):

1. [info] E1 — team_profile joins match records to FIFA squads across files (beyond spec)
2. [info] E2 — accent/state-aware team-name resolution with ambiguity reporting
3. [info] E3 — cross-source match de-duplication prevents double-counting in standings/stats

## Reproduce

```bash
cd "experiments/adrianco/experiment-105-metaharness-hard-mtp/brazil-routed/runs/agent=claude-code_effort=low_language=erlang_model=claude-haiku-5-5_prompt=neutral_stack=none/rep1"
cat scores.json          # stored mechanical scores (build/test/lint)
cat ../../REQUIREMENTS.json   # pinned R1–R12 checklist
# optional full re-run (slow, not required for evaluation):
rebar3 compile && rebar3 eunit
```
