# Evaluation: agent=claude-code effort=low language=rust model=claude-haiku-5-5 prompt=neutral stack=none · rep 1

## Summary

- **Factors:** language=rust, agent=claude-code, model=claude-haiku-5-5, effort=low, prompt=neutral, stack=none
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list `REQUIREMENTS.json`)
- **Tests:** 48 passed / 0 failed / 0 skipped (48 effective)
- **Build:** pass (test_coverage=1.0 from scores.json ⇒ build + all tests passed)
- **Lint:** pass — code_quality=0.83 from scores.json
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 3 info)

The `neutral` prompt factor prescribes no methodology, so it adds no extra `P*`
requirements — TASK.md (via the pinned `REQUIREMENTS.json`) is the whole spec.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | MCP server exposing tools/handlers | ✓ implemented | `src/rpc.rs:17` handle_line (initialize/tools-list/tools-call/ping); `src/tools.rs:70` 7 tool defs; `tests/protocol.rs` |
| R2 | Load & use datasets in data/kaggle/ | ✓ implemented | `src/data.rs:288` load_from_dir reads 6 CSVs; `tests/bdd_scenarios.rs:29` asserts 6 sources, all >0 rows, >10k matches |
| R3 | Match query by team (home/away/either) | ✓ implemented | `src/query.rs:53` MatchFilter.team × Venue::{Any,Home,Away}; `search_matches` tool `src/tools.rs:335` |
| R4 | Filter by date range and/or season | ✓ implemented | `src/query.rs:38-52` season/date_from/date_to; `tests/bdd_scenarios.rs:217` date-range case |
| R5 | Filter by competition (Brasileirão/Copa/Libertadores) | ✓ implemented | `src/data.rs:59` canonical_competition; `tests/bdd_scenarios.rs:145` cup_and_libertadores_are_queryable |
| R6 | Team W/L/D record + goals for/against | ✓ implemented | `src/query.rs:151` team_stats, `Record` (wins/draws/losses/goals); `team_record` tool `src/tools.rs:353` |
| R7 | Player search by name | ✓ implemented | `src/query.rs:373` find_players name filter; `tests/bdd_scenarios.rs:168` Neymar lookup |
| R8 | Players by nationality/club with ratings | ✓ implemented | `src/query.rs:337` PlayerFilter (nationality/club/position/min_overall); `format_player` shows Overall `src/tools.rs:310` |
| R9 | Season standings computed from matches | ✓ implemented | `src/query.rs:213` standings(); `tests/bdd_scenarios.rs:117` asserts points == 3W+D, sorted |
| R10 | Aggregate stats (avg goals, home/away, biggest wins) | ✓ implemented | `src/query.rs:302` league_stats, `:320` biggest_wins, `:248` venue_ranking; `tests/bdd_scenarios.rs:186` |
| R11 | Head-to-head between two teams | ✓ implemented | `src/query.rs:183` head_to_head; `head_to_head` tool `src/tools.rs:375`; `tests/bdd_scenarios.rs:107` |
| R12 | Automated tests covering query capabilities | ✓ implemented | 48 tests (test_coverage=1.0); `tests/bdd_scenarios.rs:211` 20-sample-question suite |

## Build & Test

Build/test were **not re-run** — stored mechanical scores from `scores.json` are used
per the skill (do-not-re-run rule):

```text
scores.json: test_coverage=1.0, defect_rate=1.0, code_quality=0.8333,
             idiomatic=0.82, maintainability=0.4705, token_efficiency=0.0167
```

`test_coverage=1.0` ⇒ the crate built and **all 48 tests passed**. (The agent's own
log shows one transient `E0277: MatchBatch doesn't implement Debug` compile error
mid-run, which it then fixed — `src/data.rs:97` now carries `#[derive(Debug, Default)]`;
the final scored state is green.)

Skip/ignore scan: `grep -rE "#\[ignore\]|#\[cfg\(ignore\)\]"` over `*.rs` → **none**.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source, src+tests) | 2,725 |
| Files (excl. target/.git) | 32 (incl. 6 data CSVs) |
| Rust source files | 10 src + 2 integration-test files |
| Dependencies (Cargo.toml) | 0 (std only) |
| Tests total | 48 |
| Tests effective | 48 |
| Skip ratio | 0% |
| Build duration | not measured (scores read, not re-run) |

## Findings

Full list in `findings.jsonl`. No critical/high/medium findings.

1. [low] Cross-file match de-dup key `(competition, season, home, away)` may collapse legitimately distinct matches (`src/data.rs:315`).
2. [info] BR-Football rows infer season from the date rather than a season column (`src/data.rs:249`).
3. [info] Enhancement: two aggregate tools beyond spec — `league_stats`, `venue_ranking` (`src/tools.rs:12`).
4. [info] Enhancement: dependency-free, std-only implementation with hand-written JSON/CSV/date parsers (builds offline).

## Reproduce

```bash
cd "experiments/adrianco/experiment-105-metaharness-hard-mtp/brazil-routed/runs/agent=claude-code_effort=low_language=rust_model=claude-haiku-5-5_prompt=neutral_stack=none/rep1"
cat scores.json                                             # stored mechanical scores (test_coverage=1.0)
grep -rE "#\[ignore\]|#\[cfg\(ignore\)\]" . --include="*.rs"   # skip scan -> none
grep -rc "#\[test\]" --include="*.rs" src tests              # 48 tests total
# Optional full re-run (not required; slow): cargo test
```
