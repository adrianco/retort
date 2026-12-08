# Evaluation: agent=claude-code effort=low language=clojure model=claude-haiku-5-5 prompt=neutral stack=none · rep 1

## Summary

- **Factors:** language=clojure, model=claude-haiku-5-5, agent=claude-code, effort=low, prompt=neutral, stack=none
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list from `REQUIREMENTS.json`)
- **Tests:** 181 assertions across 79 deftests passed / 0 failed / 0 skipped (181 effective) — from `test_coverage=1.0`
- **Build:** pass (`test_coverage=1.0` from `scores.json` ⇒ build + all tests ran)
- **Lint:** pass — `code_quality=0.9167` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 2 info)

Scores cited from `scores.json` (inline-gate scores for this run): `test_coverage=1.0`, `code_quality=0.9167`, `defect_rate=0.9455`, `maintainability=0.825`, `idiomatic=0.88`. No build/test/lint was re-run.

## Requirements

Pinned checklist (`brazil-routed/REQUIREMENTS.json`, 12 items, constant denominator).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | MCP server exposing tools/handlers | ✓ implemented | `mcp.clj:46 serve`, JSON-RPC 2.0 initialize/ping/tools/list/tools/call; `tools.clj:225 tool-specs` registers 7 tools |
| R2 | Loads datasets in data/kaggle | ✓ implemented | `data.clj:98 match-sources` reads 5 match CSVs + `data.clj:235` fifa_data.csv (all 6 files) |
| R3 | Match query by team (home/away/either) | ✓ implemented | `queries.clj:98 find-matches` + `teams-ok?`/`roles-for` with venue; tool `search_matches` |
| R4 | Filter by date range and/or season | ✓ implemented | `queries.clj:25 scope-of` → season + date-from/date-to in `scoped?` (`queries.clj:68`) |
| R5 | Filter by competition (Brasileirão/Copa do Brasil/Libertadores) | ✓ implemented | `normalize.clj parse-competition`; `queries.clj:68 scoped?` competition filter; all three competitions loaded |
| R6 | Team match history W/L/D + goals for/against | ✓ implemented | `queries.clj:113 team-record` returns wins/draws/losses/goals-for/goals-against/win-rate |
| R7 | Player search by name | ✓ implemented | `queries.clj:251 search-players` :name via `contains-fold?`; tool `search_players` |
| R8 | Players by nationality/club with ratings | ✓ implemented | `queries.clj:251 search-players` nationality/club filters, returns :overall; see low finding on skill-attribute depth |
| R9 | Season standings computed from matches | ✓ implemented | `queries.clj:196 standings` computes points (3/1/0), GD, positions from match rows |
| R10 | Aggregate statistics | ✓ implemented | `queries.clj:212 league-stats` avg goals/match, home/draw/away %, biggest wins |
| R11 | Head-to-head between two teams | ✓ implemented | `queries.clj:137 head-to-head` returns a-wins/b-wins/draws/goals; tool `head_to_head` |
| R12 | Automated tests covering query capabilities | ✓ implemented | 79 deftests / 181 assertions across 5 namespaces; `test_coverage=1.0` ⇒ all ran and passed |

No requirement scored partial or missing. R8 fully satisfies the stated capability (nationality/club filter + ratings); a low finding notes that detailed FIFA skill columns are not parsed.

## Build & Test

Not re-run — stored scores used per skill policy.

```text
scores.json: test_coverage=1.0  (⇒ `clojure -M:test` built and ran all tests green)
Test entry: test/brazilian_soccer/test_runner.clj  (:test alias, exits non-zero on any fail/error)
79 deftests / 181 (is|are) assertions; 0 skipped (no #_, (comment, ^:skip, or disabled tests found)
```

```text
code_quality=0.9167  → Lint: pass
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 1077 |
| Lines of code (tests) | 599 |
| Files (src + test) | 13 |
| Dependencies | 3 (clojure, data.csv, data.json) |
| Tests total (deftests) | 79 |
| Assertions | 181 |
| Tests effective | 181 |
| Skip ratio | 0% |
| Build duration | not re-run (stored scores used) |

## Findings

Top findings (full list in `findings.jsonl`):

1. [low] R8 — player search returns overall/potential but not detailed FIFA skill attributes (`data.clj:210`). Core R8 (nationality/club filter + rating) is implemented.
2. [info] Data-cleaning layer beyond spec: state inference, cross-file de-duplication, cup-final labelling (`data.clj:119,179,166`).
3. [info] Standings use a simplified, documented tie-break (`queries.clj:196`).

## Reproduce

```bash
cd "experiments/adrianco/experiment-105-metaharness-hard-mtp/brazil-routed/runs/agent=claude-code_effort=low_language=clojure_model=claude-haiku-5-5_prompt=neutral_stack=none/rep1"
cat scores.json                                   # stored mechanical scores (test_coverage=1.0)
grep -rho "deftest" test/ | wc -l                 # 79 deftests
grep -rhoE "\(is |\(are " test/ | wc -l           # 181 assertions
grep -rnE "#_\(deftest|\(comment|\^:skip" test/   # 0 skipped/disabled
# Optional full re-run (NOT required; slow):
# clojure -M:test
```
