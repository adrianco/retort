# Evaluation: rest-api-crud · agent=hermes-local model=Qwen3-Coder-Next-4bit prompt=neutral stack=m80 · rep 1

## Summary

- **Factors:** language=python, agent=hermes-local, model=mlxlocal/mlx-community--Qwen3-Coder-Next-4bit, prompt=neutral, effort=default, stack=m80
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 12 passed / 0 failed / 0 skipped (12 effective) — from `test_coverage=0.97`, `defect_rate=1.0`
- **Build:** pass (not re-run — `defect_rate=1.0` + `test_coverage=0.97` from `scores.json`)
- **Lint:** pass — `code_quality=0.7888` from `scores.json`
- **Architecture:** `run-summary` skill unavailable in this session — not generated
- **Findings:** 2 items in `findings.jsonl` (0 critical, 0 high, 1 medium, 1 low)

Scores read from `scores.json` (inline gate output), not re-run:
`test_coverage=0.97, defect_rate=1.0, code_quality=0.7888, maintainability=1.0, idiomatic=0.6, token_efficiency=0.0079`.

## Requirements

Pinned checklist from `rest-api-crud/REQUIREMENTS.json` (constant denominator = 12). The `neutral` prompt prescribes no methodology and adds no checkable instruction beyond "include tests" (already R12), so there are no `P*` requirements.

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `app.py:55` `create_book`; persisted at `app.py:77`; `test_create_book` |
| R2 | GET /books lists all books | ✓ implemented | `app.py:91` `list_books`; `test_list_books` |
| R3 | GET /books ?author= filter | ✓ implemented | `app.py:94,98-102`; `test_list_books_by_author` |
| R4 | GET /books/{id} single book (404 if absent) | ✓ implemented | `app.py:109` `get_book`, 404 at `app.py:116`; `test_get_book`, `test_get_book_not_found` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `app.py:121` `update_book`; `test_update_book`, `test_update_book_not_found` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `app.py:157` `delete_book`; `test_delete_book`, `test_delete_book_not_found` |
| R7 | Data stored in SQLite | ✓ implemented | `app.py:3,13` sqlite3; table DDL `app.py:29-37` |
| R8 | JSON responses + correct status codes | ✓ implemented | `jsonify(...)` with 201/200/404/400 throughout `app.py:52-169` |
| R9 | Validation: title and author required | ✓ implemented | `app.py:67-71` (POST), `app.py:140-144` (PUT); `test_create_book_missing_title`/`_author` |
| R10 | GET /health health check | ✓ implemented | `app.py:49` `health_check`; `test_health_check` |
| R11 | README.md with setup/run instructions | ✓ implemented | `README.md:15-27` install + run; `README.md:91-96` testing |
| R12 | ≥ 3 unit/integration tests | ✓ implemented | 12 tests in `test_app.py`; `test_coverage=0.97` (> 0) |

## Build & Test

Not re-run — stored scores stand in (per skill step 2):

```text
scores.json: test_coverage=0.97  defect_rate=1.0  (build + tests passed)
```

Test suite: 12 functions in `test_app.py`, 0 skips (`grep pytest.skip|xfail` → 0). Covers every endpoint plus not-found (404) and validation (400) paths.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (app.py) | 173 |
| Lines of code (test_app.py) | 268 |
| Source files | 4 (app.py, test_app.py, README.md, requirements.txt) |
| Dependencies | 1 (Flask==2.3.3) |
| Tests total | 12 |
| Tests effective | 12 |
| Skip ratio | 0% |

## Findings

Full list in `findings.jsonl`:

1. [medium] Test DB isolation broken — `test_app.py:8` sets `DATABASE` env var but `app.py:7` hardcodes `books.db` and never reads it, so tests hit the real DB and the `test_books.db` cleanup is a no-op.
2. [low] `app.py:172` runs Flask with `debug=True` — Werkzeug debugger is an RCE risk if exposed.

No requirement is unmet; both findings are quality/hygiene, not spec gaps.

## Reproduce

```bash
cd "experiments/adrianco/experiment-99-metaharness-router/rest-api-crud/runs/agent=hermes-local_effort=default_language=python_model=mlxlocal/mlx-community--Qwen3-Coder-Next-4bit_prompt=neutral_stack=m80/rep1"
cat scores.json                                   # stored build/test/quality scores
cat ../../../REQUIREMENTS.json                    # pinned 12-item checklist
grep -nE "^def test_" test_app.py                 # 12 tests
grep -rEn "pytest\.skip|xfail" . --include="*.py" # 0 skips
```
