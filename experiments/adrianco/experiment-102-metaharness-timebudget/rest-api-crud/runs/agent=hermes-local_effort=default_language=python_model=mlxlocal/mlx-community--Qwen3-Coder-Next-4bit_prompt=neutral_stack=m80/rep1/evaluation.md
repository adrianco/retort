# Evaluation: rest-api-crud · rep 1

## Summary

- **Factors:** language=python, model=mlxlocal/mlx-community--Qwen3-Coder-Next-4bit, agent=hermes-local, prompt=neutral, stack=m80, effort=default
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`, R1–R12)
- **Tests:** 23 passed / 0 failed / 0 skipped (23 effective)
- **Build:** pass — (not re-run; `defect_rate=1.0`, `test_coverage=0.92` from `scores.json`)
- **Lint:** pass — `code_quality=0.7889` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 2 low, 1 info)

Scores (from `scores.json`, computed at scoring time — not re-run): test_coverage=0.92, defect_rate=1.0, code_quality=0.7889, maintainability=0.9818, idiomatic=0.6, token_efficiency=0.0082.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `app.py:126 create_book`; test `test_create_book` (test_app.py:79) |
| R2 | GET /books lists all books | ✓ implemented | `app.py:97 get_books`; test `test_get_books_empty` (test_app.py:71) |
| R3 | GET /books supports ?author= filter | ✓ implemented | `app.py:103-106` case-insensitive contains; tests test_app.py:253,274 |
| R4 | GET /books/{id} returns one book (404 if absent) | ✓ implemented | `app.py:114 get_book`, 404 at :120; tests test_app.py:158,231 |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `app.py:153 update_book`; test `test_update_book` (test_app.py:163) |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `app.py:187 delete_book`; test `test_delete_book` (test_app.py:203) |
| R7 | Data stored in SQLite/embedded DB | ✓ implemented | `app.py:17 sqlite:///books.db`, SQLAlchemy `Book` model app.py:33-41 |
| R8 | JSON responses with appropriate status codes | ✓ implemented | `jsonify` throughout; 201/200/404/400/500 returned; README.md:126-139 |
| R9 | Input validation: title and author required | ✓ implemented | `app.py:55-63 validate_book_data`; tests test_app.py:100,116,290,297 |
| R10 | GET /health health-check endpoint | ✓ implemented | `app.py:89 health_check`; tests test_app.py:47-65 |
| R11 | README.md with setup and run instructions | ✓ implemented | README.md install (:19-26), run (:30-36), tests (:103-107) |
| R12 | At least 3 unit/integration tests | ✓ implemented | 23 tests in test_app.py; test_coverage=0.92 (>0) |

No prompt-factor requirements: `prompt=neutral` prescribes no methodology (prompts/neutral.md), so there are no checkable `P*` instructions.

## Build & Test

Build and tests were **not re-run** — stored scores stand in (per skill §2):

```text
scores.json: test_coverage=0.92, defect_rate=1.0  (1.0 ⇒ build + tests succeeded)
_agent_stdout.log: "All 23 tests pass."
```

```text
pytest (per agent): 23 passed, 0 failed, 0 skipped
grep skip/xfail in test_app.py: 0
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 551 (app.py 208 + test_app.py 343) |
| Files | 15 (incl. caches/logs); 4 source deliverables |
| Dependencies | 3 (flask, flask-sqlalchemy, pytest) |
| Tests total | 23 |
| Tests effective | 23 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

Top findings (full list in `findings.jsonl`):

1. [low] README lists 400 for missing request body; actual (and tested) behavior is 415 — README.md:131 vs test_app.py:306
2. [low] PUT allows setting title/author to empty string — app.py:166 skips required checks on update
3. [info] Validation exceeds spec (year range + ISBN format) — app.py:65-84 (positive, beyond requirements)

## Reproduce

```bash
cd "experiments/adrianco/experiment-102-metaharness-timebudget/rest-api-crud/runs/agent=hermes-local_effort=default_language=python_model=mlxlocal/mlx-community--Qwen3-Coder-Next-4bit_prompt=neutral_stack=m80/rep1"
cat scores.json                      # stored mechanical scores (build/test/lint — not re-run)
grep -cE "def test_" test_app.py     # 23
grep -cE "pytest\.skip|xfail" test_app.py  # 0
# optional verification: pip install -r requirements.txt && pytest -q
```
