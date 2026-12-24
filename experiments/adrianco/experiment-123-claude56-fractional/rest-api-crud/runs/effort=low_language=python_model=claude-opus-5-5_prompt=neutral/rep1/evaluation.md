# Evaluation: rest-api-crud · effort=low language=python model=claude-opus-5-5 prompt=neutral · rep 1

## Summary

- **Factors:** language=python, model=claude-opus-5-5, prompt=neutral, effort=low
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 6 passed / 0 failed / 0 skipped (6 effective)
- **Build:** pass — from stored scores (`defect_rate=1.0`, `test_coverage=0.98` in scores.json)
- **Lint:** pass — `code_quality=0.79` from scores.json
- **Architecture:** see `summary/index.md`
- **Findings:** 0 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low)

## Requirements

Checklist from pinned `rest-api-crud/REQUIREMENTS.json` (constant denominator = 12).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `app.py:59 create_book` INSERTs all 4 fields; `test_app.py:21 test_create_and_get` |
| R2 | GET /books lists all | ✓ implemented | `app.py:73 list_books`; `test_app.py:36 test_list_and_author_filter` |
| R3 | GET /books ?author= filter | ✓ implemented | `app.py:75-77` WHERE author=?; `test_app.py:40` asserts filtered result |
| R4 | GET /books/{id} single (404 if absent) | ✓ implemented | `app.py:82 get_book`, `not_found()` 404; `test_app.py:26`, `test_app.py:54` |
| R5 | PUT /books/{id} updates | ✓ implemented | `app.py:87 update_book` partial update; `test_app.py:44 test_update` |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `app.py:105 delete_book` 204/404; `test_app.py:52 test_delete` |
| R7 | Data stored in SQLite | ✓ implemented | `app.py:31 sqlite3.connect`, `CREATE TABLE books` at `app.py:41-45` |
| R8 | JSON + appropriate status codes | ✓ implemented | `jsonify` throughout; 201/200/400/404/204 across handlers |
| R9 | Validation: title & author required | ✓ implemented | `app.py:9 validate()` rejects empty title/author; `test_app.py:29 test_validation` |
| R10 | GET /health health check | ✓ implemented | `app.py:54 health` returns `{status: ok}`; `test_app.py:16 test_health` |
| R11 | README with setup/run instructions | ✓ implemented | `README.md` Setup/Run/Endpoints/Test sections |
| R12 | ≥ 3 unit/integration tests | ✓ implemented | 6 test functions in `test_app.py`; `test_coverage=0.98` |

## Build & Test

Scores read from `scores.json` (no re-run per skill; retort's scorers already executed the toolchain):

```text
scores.json: test_coverage=0.98, defect_rate=1.0, code_quality=0.7889,
             maintainability=0.9416, idiomatic=0.80, token_efficiency=0.0271
```

`defect_rate=1.0` ⇒ build + tests succeeded. `test_coverage=0.98` ⇒ tests ran and passed with ~98% line coverage (uncovered lines ≈ the `__main__` block, `app.py:115-116`).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 172 (app.py 116, test_app.py 56) |
| Files | 12 (incl. archive artifacts; 4 authored: app.py, test_app.py, requirements.txt, README.md) |
| Dependencies | 2 (flask, pytest) |
| Tests total | 6 |
| Tests effective | 6 |
| Skip ratio | 0% |
| Build duration | not re-run (stored scores used) |

## Findings

No findings — all 12 pinned requirements are implemented with test evidence, tests pass, and there are no skipped/disabled tests. `findings.jsonl` is empty.

## Reproduce

```bash
cd "experiments/adrianco/experiment-123-claude56-fractional/rest-api-crud/runs/effort=low_language=python_model=claude-opus-5-5_prompt=neutral/rep1"
cat scores.json                                   # stored build/test/lint scores
cat ../../../REQUIREMENTS.json                    # pinned 12-requirement checklist
grep -rE "pytest\.skip|@pytest\.mark\.skip|xfail" . --include="*.py" | wc -l   # 0 skips
grep -cE "^def test_" test_app.py                 # 6 tests
```
