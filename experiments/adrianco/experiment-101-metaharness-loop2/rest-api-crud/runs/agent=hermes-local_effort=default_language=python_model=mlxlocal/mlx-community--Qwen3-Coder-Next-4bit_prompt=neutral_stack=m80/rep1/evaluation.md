# Evaluation: rest-api-crud · agent=hermes-local model=Qwen3-Coder-Next-4bit prompt=neutral stack=m80 · rep 1

## Summary

- **Factors:** language=python, agent=hermes-local, model=mlxlocal/mlx-community--Qwen3-Coder-Next-4bit, framework=unknown (Flask, inferred from code), prompt=neutral, effort=default, stack=m80
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list from `REQUIREMENTS.json`)
- **Tests:** 11 passed / 0 failed / 0 skipped (11 effective) — `test_coverage=0.95` from `scores.json`
- **Build:** pass — not re-run (`defect_rate=1.0` from `scores.json`)
- **Lint:** pass — `code_quality=0.789` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 2 low, 2 info)

Neutral prompt (`prompts/neutral.md`) prescribes no methodology and adds no checkable `P*` requirements, so TASK.md / `REQUIREMENTS.json` is the whole spec.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `app.py:47` `create_book`; persisted via INSERT `app.py:65`; `test_create_book` |
| R2 | GET /books lists all books | ✓ implemented | `app.py:74` `get_books`; `test_get_books` |
| R3 | GET /books supports ?author= filter | ✓ implemented | `app.py:82-83` `WHERE author = ?`; `test_get_books_by_author` |
| R4 | GET /books/{id} returns single book (404 if absent) | ✓ implemented | `app.py:90` `get_book`, 404 at `app.py:99`; `test_get_book_by_id`, `test_get_book_not_found` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `app.py:103` `update_book` (dynamic partial update); `test_update_book` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `app.py:155` `delete_book`; `test_delete_book`, `test_delete_nonexistent_book` |
| R7 | Data stored in SQLite | ✓ implemented | `sqlite3` + `books.db`, schema at `app.py:26-35` |
| R8 | JSON responses with appropriate status codes | ✓ implemented | `jsonify(...)` with 201/200/404/400 throughout `app.py` |
| R9 | Validation: title and author required | ✓ implemented | `app.py:53-56` returns 400; `test_create_book_missing_title`, `test_create_book_missing_author` |
| R10 | GET /health health-check | ✓ implemented | `app.py:42` `health_check` returns `{"status":"healthy"}` 200; `test_health_check` |
| R11 | README.md with setup/run instructions | ✓ implemented | `README.md` — install, run, endpoints, testing sections |
| R12 | At least 3 unit/integration tests | ✓ implemented | `test_app.py` — 11 tests; `test_coverage=0.95` |

## Build & Test

Build and tests were **not re-run** — stored mechanical scores stand in (per the evaluate-run skill):

```text
scores.json:
  test_coverage = 0.95   (build + tests passed; 1.0 = all pass)
  defect_rate   = 1.0    (build + test succeeded)
  code_quality  = 0.789
  maintainability = 0.998
  idiomatic     = 0.55
  token_efficiency = 0.0177
```

Test inventory (static): 11 `def test_*` methods in `test_app.py`, 0 skips/xfail.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 394 (app.py 172 + test_app.py 222) |
| Files (source, excl. artifacts) | 7 |
| Dependencies | 1 (Flask==3.0.0) |
| Tests total | 11 |
| Tests effective | 11 |
| Skip ratio | 0% |
| Build duration | not re-run (scores from scores.json) |

## Findings

All findings are low/info; none affect spec conformance:

1. [low] App runs with `debug=True` bound to `0.0.0.0` — `app.py:172`
2. [low] Deprecated `datetime.utcnow()` for `created_at` — `app.py:67`
3. [info] No type validation on `year` (beyond spec) — `app.py:60`
4. [info] 11 tests cover all routes/validation (exceeds the ≥3 minimum) — `test_app.py`

## Reproduce

```bash
cd "experiments/adrianco/experiment-101-metaharness-loop2/rest-api-crud/runs/agent=hermes-local_effort=default_language=python_model=mlxlocal/mlx-community--Qwen3-Coder-Next-4bit_prompt=neutral_stack=m80/rep1"
cat scores.json                                   # stored mechanical scores (build/test/lint)
cat ../../../../../../REQUIREMENTS.json           # pinned 12-requirement checklist
grep -cE "def test_" test_app.py                  # 11 tests
grep -rE "skip|xfail" test_app.py | wc -l         # 0 skips
```
