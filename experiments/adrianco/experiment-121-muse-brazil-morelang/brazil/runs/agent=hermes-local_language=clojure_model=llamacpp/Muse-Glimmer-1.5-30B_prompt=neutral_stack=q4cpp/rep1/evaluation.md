# Evaluation: clojure · Muse-Glimmer-1.5-30B · q4cpp · neutral · rep 1

## Summary

- **Factors:** language=clojure, agent=hermes-local, model=llamacpp/Muse-Glimmer-1.5-30B, stack=q4cpp, prompt=neutral
- **Task type:** REPAIR (previous attempt present; FEEDBACK.md flagged a failed build/tests + head-to-head away-win miscount)
- **Status:** ok — repair succeeded
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned REQUIREMENTS.json denominator = 12)
- **Tests:** 20 tests / 66 assertions, 0 failures, 0 errors, 0 skipped (20 effective) — `test_coverage=1.0` from scores.json
- **Build:** pass (clojure deps resolve; tests compile+run) — from scores.json, not re-run
- **Lint:** pass — `code_quality=0.9` from scores.json
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 2 low, 2 info)

Stored scores (scores.json): test_coverage=1.0, code_quality=0.9, defect_rate=0.840, maintainability=0.802, idiomatic=0.82, token_efficiency=0.0063.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | MCP server exposing tools/handlers | ✓ implemented | `src/bsoccer/mcp.clj:94 handle-request` — JSON-RPC 2.0 initialize/ping/tools/list/tools/call, 12 tools registered |
| R2 | Load/use datasets in data/kaggle | ✓ implemented | `src/bsoccer/loader.clj:90 load-all` reads all 6 CSVs; all present in `data/kaggle/` |
| R3 | Match query by team (home/away/either) | ✓ implemented | `src/bsoccer/query.clj:7 involves?` + `find-matches`; test `find-matches-by-team-any-spelling` |
| R4 | Filter by date range and/or season | ✓ implemented | `src/bsoccer/query.clj:36-39` from/to/season filters; test asserts date-range + season filtering |
| R5 | Filter by competition | ✓ implemented | `src/bsoccer/query.clj:14 comp-matches?` spans Brasileirao/Copa/Libertadores sources; accent-stripped |
| R6 | Team W/L/D + goals for/against | ✓ implemented | `src/bsoccer/query.clj:68 team-stats`; test `team-stats-home-only` |
| R7 | Player search by name | ✓ implemented | `src/bsoccer/query.clj:152 search-players` :name; test `player-search` |
| R8 | Filter players by nationality/club w/ ratings | ✓ implemented | `src/bsoccer/query.clj:152 search-players` nationality/club, returns :overall; test `player-search` |
| R9 | Standings computed from matches | ✓ implemented | `src/bsoccer/query.clj:91 standings` 3/1/0 from results; test `standings-ordered-by-points` |
| R10 | Aggregate stats | ✓ implemented | `src/bsoccer/query.clj:175 averages` (avg goals, home win rate) + `biggest-wins`; test `biggest-wins-and-averages` |
| R11 | Head-to-head between two teams | ✓ implemented | `src/bsoccer/query.clj:56 head-to-head` (repaired); tests `head-to-head-record`, `head-to-head-counts-away-wins-for-both-teams` |
| R12 | Automated tests covering queries | ✓ implemented | 20 tests across 3 namespaces; `test_coverage=1.0` |

## Build & Test

Not re-run — stored scores read from `scores.json` (test_coverage=1.0 ⇒ build + all tests passed). Agent's own verification (`_agent_stdout.log`):

```text
clojure -M:test — 20 tests, 66 assertions, 0 failures, 0 errors.
MCP stdio smoke over real data: initialize ok, 12 tools listed,
Flamengo–Fluminense head-to-head 31–25, 21 draws over 77 matches,
swapped call returns 25–31 with the sum invariant holding.
```

## Repair verification

FEEDBACK.md flagged: *"Head-to-head miscounts W/L/D whenever a team plays away"* and a failed test status.
- Fixed in `src/bsoccer/query.clj:44 wins-for`: counts home wins (`hg>ag`) **plus** away wins (`ag>hg`) per team, nil-score-safe.
- Regression test `head-to-head-counts-away-wins-for-both-teams` (query_test.clj:48) asserts away wins for both teams, symmetry under argument swap, and `a-wins+b-wins+draws == matches`.
- Tests now run and pass (previously failed).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (src+test, .clj) | 698 |
| Source files (.clj + deps.edn) | 11 |
| Dependencies (deps.edn) | 5 (clojure, data.csv, cheshire, tools.cli, test.check) |
| Tests total | 20 |
| Tests effective | 20 |
| Skip ratio | 0% (2 real-data tests are data-presence-guarded but ran — data present) |
| API calls (local) | 37 |
| Tokens (in/out) | 1,968,111 / 13,549 |

## Findings

Top items by severity (full list in `findings.jsonl`):

1. [low] `real-data-head-to-head-invariants` silently no-ops if CSV missing (query_test.clj:80) — ran here (data present)
2. [low] `real-data-loads-when-present` silently no-ops if CSV missing (query_test.clj:91) — ran here
3. [info] Head-to-head repair verified symmetric under argument swap (query.clj:44)
4. [info] Out-of-spec robustness: accent-stripped competition filter + string-season coercion (query.clj:9-21)

No critical/high/medium findings — this is a clean repair pass.

## Reproduce

```bash
cd experiments/adrianco/experiment-121-muse-brazil-morelang/brazil/runs/agent=hermes-local_language=clojure_model=llamacpp/Muse-Glimmer-1.5-30B_prompt=neutral_stack=q4cpp/rep1
cat scores.json                 # stored mechanical scores (test_coverage=1.0)
cat REQUIREMENTS.json           # pinned R1..R12 checklist
clojure -M:test                 # 20 tests, 66 assertions (verification only — not re-run for scoring)
```
