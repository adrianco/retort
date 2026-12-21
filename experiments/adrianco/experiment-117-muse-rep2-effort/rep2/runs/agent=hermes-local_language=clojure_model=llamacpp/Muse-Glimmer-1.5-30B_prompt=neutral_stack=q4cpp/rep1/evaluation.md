# Evaluation: clojure · Muse-Glimmer-1.5-30B / hermes-local / q4cpp · rep 1

## Summary

- **Factors:** language=clojure, model=llamacpp/Muse-Glimmer-1.5-30B, agent=hermes-local, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list from `REQUIREMENTS.json`)
- **Tests:** 6 passed / 0 failed / 0 skipped (6 effective) — `test_coverage=1.0` from `scores.json`
- **Build:** pass (implied by `test_coverage=1.0`; not re-run)
- **Lint:** pass — `code_quality=0.9167` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info)

## Requirements

Checklist is the pinned `REQUIREMENTS.json` (constant denominator = 12, comparable across runs).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `handlers.clj:44-54` :create → `db.clj:18-22` create-book!; test `create-and-get-test` |
| R2 | GET /books lists all | ✓ implemented | `handlers.clj:41-43` :list → `db.clj:27-31` find-books; test `list-and-filter-test` |
| R3 | GET /books ?author= filter | ✓ implemented | `db.clj:27-31` LIKE with escape; `handlers.clj:42` reads author param; tested in `list-and-filter-test` |
| R4 | GET /books/{id} single + 404 | ✓ implemented | `handlers.clj:55-60` :get-one returns 404 if absent; tests `create-and-get-test`, `not-found-test` |
| R5 | PUT /books/{id} updates | ✓ implemented | `handlers.clj:61-73` :update → `db.clj:36-38`; test `update-and-delete-test` |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `handlers.clj:74-79` :delete → `db.clj:40-41`, 204; test `update-and-delete-test` |
| R7 | Data in SQLite / embedded DB | ✓ implemented | `db.clj:5-16` sqlite subprotocol + CREATE TABLE; sqlite-jdbc dep in `deps.edn` |
| R8 | JSON responses + HTTP status codes | ✓ implemented | `handlers.clj:9-15` json-response; 201/200/404/400/204/500 across handlers |
| R9 | Validation: title & author required | ✓ implemented | `handlers.clj:25-33` validate-book!; test `validation-test` |
| R10 | GET /health endpoint | ✓ implemented | `handlers.clj:39-40` :health → `{"status":"ok"}`; test `health-test` |
| R11 | README with setup & run | ✓ implemented | `README.md` — endpoints, Setup, Run, env vars, example, Tests |
| R12 | ≥3 unit/integration tests | ✓ implemented | 6 `deftest`s in `handlers_test.clj`; `test_coverage=1.0` |

No prompt-factor requirements: the `neutral` prompt prescribes no methodology beyond "include tests" (already R12).

## Build & Test

Build and tests were **not re-run** — scores read from `scores.json` (inline gate; run not yet in `retort.db`):

```text
scores.json: test_coverage=1.0  code_quality=0.9167  maintainability=0.9130
             defect_rate=0.6476  idiomatic=0.35  token_efficiency=0.00275
```

`test_coverage=1.0` ⇒ `clj -M:test` built the project and all 6 integration tests passed (ring-mock against a fresh temp SQLite DB per test; see `handlers_test.clj`). Zero skipped/disabled tests (`grep` for skip patterns → 0).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source + test, .clj) | 258 |
| Files (src + test) | 5 |
| Dependencies (deps.edn) | 7 runtime + 1 test (ring-mock) |
| Tests total | 6 |
| Tests effective | 6 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

Top findings (full list in `findings.jsonl`) — all `info`-level enhancements, no deductions:

1. [info] E1 — Author filter escapes SQL LIKE metacharacters (`db.clj:24-31`)
2. [info] E2 — Malformed-JSON + typed-field validation beyond the required title/author check (`handlers.clj:99-111`, `25-33`)
3. [info] E3 — Transactional insert with read-back and global exception middleware (`db.clj:18-22`, `handlers.clj:92-97`)

## Reproduce

```bash
cd "experiments/adrianco/experiment-117-muse-rep2-effort/rep2/runs/agent=hermes-local_language=clojure_model=llamacpp/Muse-Glimmer-1.5-30B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                      # stored mechanical scores (test_coverage=1.0)
cat ../../../../REQUIREMENTS.json     # pinned 12-requirement checklist
grep -rnE "\(deftest" test | wc -l   # 6 tests
# build/test (only if re-verifying — not required): clj -M:test
```
