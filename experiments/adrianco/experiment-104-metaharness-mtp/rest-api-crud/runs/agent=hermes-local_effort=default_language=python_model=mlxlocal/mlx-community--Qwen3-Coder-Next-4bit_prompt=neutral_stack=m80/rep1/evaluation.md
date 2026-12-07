# Evaluation: rest-api-crud · agent=hermes-local model=Qwen3-Coder-Next-4bit stack=m80 · rep 1

## Summary

- **Factors:** language=python, agent=hermes-local, model=mlxlocal/mlx-community--Qwen3-Coder-Next-4bit, prompt=neutral, effort=default, stack=m80, framework=flask (observed)
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 11 passed / 0 failed / 0 skipped (11 effective)
- **Build:** pass (no build step; Python import) — from `scores.json` defect_rate=1.0
- **Lint:** pass — code_quality=0.79, idiomatic=0.60 (from `scores.json`)
- **Coverage:** test_coverage=0.96 (from `scores.json`)
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 2 low, 1 info)

Scores read from `scores.json` (inline gate output); build/test/lint NOT re-run.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `app.py:56-86`; `test_app.py:test_create_book` |
| R2 | GET /books lists all books | ✓ implemented | `app.py:40-54`; `test_app.py:test_get_books_empty` |
| R3 | GET /books ?author= filter | ✓ implemented | `app.py:44-50`; `test_app.py:test_get_books_with_author_filter` |
| R4 | GET /books/{id} single book (404 if absent) | ✓ implemented | `app.py:88-97`; `test_get_book_by_id`, `test_get_book_not_found` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `app.py:99-137`; `test_update_book`, `test_update_book_not_found` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `app.py:139-151`; `test_delete_book` |
| R7 | Data stored in SQLite | ✓ implemented | `app.py:20-33` sqlite3 `books` table |
| R8 | JSON responses with correct status codes | ✓ implemented | `app.py` jsonify + 200/201/400/404 throughout |
| R9 | Input validation: title and author required | ✓ implemented | `app.py:71-74`; `test_create_book_validation` |
| R10 | GET /health health check | ✓ implemented | `app.py:35-38`; `test_health_check` |
| R11 | README.md with setup/run instructions | ✓ implemented | `README.md` (setup, run, endpoints, curl, testing) |
| R12 | At least 3 unit/integration tests | ✓ implemented | `test_app.py` — 11 tests, test_coverage=0.96 |

## Build & Test

```text
# not re-run — stored scores used (SKILL.md step 2)
scores.json: test_coverage=0.96  defect_rate=1.0  maintainability=1.0
             code_quality=0.789   idiomatic=0.60   token_efficiency=0.0055
```

```text
# agent-reported (_agent_stdout.log): "All 11 tests pass"
pytest test_app.py  →  11 tests, 0 skipped (grep: 0 skip/xfail markers)
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source: app.py + test_app.py) | 351 |
| Files (excl. artifacts) | 14 (4 source: app.py, test_app.py, requirements.txt, README.md) |
| Dependencies | 2 (flask, pytest) |
| Tests total | 11 |
| Tests effective | 11 |
| Skip ratio | 0% |
| Build duration | n/a (interpreted) |

## Findings

Top findings (full list in `findings.jsonl`):

1. [low] Flask debug mode enabled in `__main__` runner — `app.py:154`
2. [low] Duplicated title/author validation block in `update_book` — `app.py:119-128`
3. [info] PUT supports partial updates beyond spec — `app.py:113-116` (positive)

No critical/high/medium findings. Clean, spec-complete implementation.

## Reproduce

```bash
cd "experiments/adrianco/experiment-104-metaharness-mtp/rest-api-crud/runs/agent=hermes-local_effort=default_language=python_model=mlxlocal/mlx-community--Qwen3-Coder-Next-4bit_prompt=neutral_stack=m80/rep1"
cat scores.json                               # stored mechanical scores (no re-run)
grep -rnE "pytest\.skip|@pytest\.mark\.skip|xfail" . --include="*.py"   # skip detection -> 0
grep -cE "^def test_" test_app.py             # 11 tests
# optional re-run: pytest test_app.py -v
```
