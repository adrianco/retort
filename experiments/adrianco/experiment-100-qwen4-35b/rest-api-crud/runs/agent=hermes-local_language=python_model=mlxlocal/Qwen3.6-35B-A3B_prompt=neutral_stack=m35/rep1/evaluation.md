# Evaluation: rest-api-crud / Qwen3.6-35B-A3B neutral m35 · rep 1

## Summary

- **Factors:** language=python, agent=hermes-local, model=mlxlocal/Qwen3.6-35B-A3B, prompt=neutral, stack=m35
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list from `REQUIREMENTS.json`)
- **Tests:** 15 passed / 0 failed / 0 skipped (15 effective)
- **Build:** pass — from `scores.json` (`test_coverage=0.99`, `defect_rate=1.0`; not re-run)
- **Lint:** pass — `code_quality=0.7888` from `scores.json`
- **Architecture:** single-file Flask app (`app.py`) + SQLite; see note below (run-summary skipped — trivial single-module app)
- **Findings:** 2 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 1 info)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `app.py:89` `create_book` INSERTs all four fields, returns 201 |
| R2 | GET /books lists all books | ✓ implemented | `app.py:106` `list_books` returns full collection |
| R3 | GET /books supports ?author= filter | ✓ implemented | `app.py:111-114` filters via `WHERE author LIKE ?`; tested `test_app.py:115` |
| R4 | GET /books/{id} single book, 404 if absent | ✓ implemented | `app.py:121` `get_book`, 404 at `:126` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `app.py:130` `update_book`, 404 + 400 validation |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `app.py:161` `delete_book`, returns 204 |
| R7 | Data stored in SQLite | ✓ implemented | `app.py:3,7,19` sqlite3, `books.db`, `CREATE TABLE books` |
| R8 | JSON responses + appropriate status codes | ✓ implemented | `jsonify` + 201/200/404/400/204 throughout `app.py` |
| R9 | Validation: title and author required | ✓ implemented | `app.py:56` `_validate_book` → 400; tested `test_app.py:63,73` |
| R10 | GET /health health check | ✓ implemented | `app.py:84` returns `{"status":"ok"}` 200 |
| R11 | README.md with setup/run instructions | ✓ implemented | `README.md` setup, deps, run, test sections |
| R12 | At least 3 unit/integration tests | ✓ implemented | 15 tests in `test_app.py`; `test_coverage=0.99` |

## Build & Test

Not re-run — scores read from `scores.json` (mechanical gate from `retort run`):

```text
test_coverage = 0.99   # build + all 15 tests passed
defect_rate   = 1.0    # build+test succeeded
code_quality  = 0.7888
maintainability = 1.0
idiomatic     = 0.62
```

Agent's own ad-hoc verification (`_agent_stdout.log`): "all 9 endpoint scenarios
(health, create, get, list, filter, update, delete, 404, validation) returned correct status codes."

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 174 (app.py) + 206 (test_app.py) = 380 |
| Files | 4 (app.py, test_app.py, README.md, + books.db generated) |
| Dependencies | 1 (flask) |
| Tests total | 15 |
| Tests effective | 15 |
| Skip ratio | 0% |

## Findings

No critical/high/medium findings. Both items are advisory:

1. [low] Author filter uses substring `LIKE '%author%'`, not exact match (`app.py:113`) — may over-match.
2. [info] `init_db()` runs at module import time (`app.py:40`).

## Reproduce

```bash
cd "experiments/adrianco/experiment-100-qwen4-35b/rest-api-crud/runs/agent=hermes-local_language=python_model=mlxlocal/Qwen3.6-35B-A3B_prompt=neutral_stack=m35/rep1"
cat scores.json                          # build/test/lint scores (not re-run)
pytest test_app.py -v                    # 15 tests, if re-verification desired
grep -c '^def test_' test_app.py         # 15
```
