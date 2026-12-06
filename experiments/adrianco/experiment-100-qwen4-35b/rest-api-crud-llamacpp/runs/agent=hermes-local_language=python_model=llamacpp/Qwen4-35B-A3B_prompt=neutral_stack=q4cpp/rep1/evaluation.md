# Evaluation: Qwen4-35B-A3B_prompt=neutral_stack=q4cpp · rep 1

## Summary

- **Factors:** language=python, model=llamacpp/Qwen4-35B-A3B, agent=hermes-local, prompt=neutral, stack=q4cpp (framework=unknown → Flask by choice)
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list `REQUIREMENTS.json`)
- **Tests:** 20 passed / 0 failed / 0 skipped (20 effective) — `test_coverage=0.98` from `scores.json`
- **Build:** pass (not re-run; `test_coverage=0.98` and `defect_rate=1.0` from `scores.json` ⇒ build + tests succeeded)
- **Lint:** pass — `code_quality=0.79` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `app.py:158 create_book` (201); `test_app.py:46` |
| R2 | GET /books lists all books | ✓ implemented | `app.py:176 list_books`; `test_app.py:103` |
| R3 | GET /books ?author= filter | ✓ implemented | `app.py:179-184` (case-insensitive); `test_app.py:114,127` |
| R4 | GET /books/{id} single book | ✓ implemented | `app.py:189 get_book` (404 at :193); `test_app.py:141,148` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `app.py:197 update_book`; `test_app.py:158` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `app.py:219 delete_book` (204); `test_app.py:197` |
| R7 | Data stored in SQLite | ✓ implemented | `app.py:21 SCHEMA`, `connect_db` (`sqlite3`), `books.db` |
| R8 | JSON responses + HTTP status codes | ✓ implemented | `jsonify` throughout; 201/200/404/400/204 |
| R9 | Validation: title & author required | ✓ implemented | `app.py:98-101`; `test_app.py:65,71,77` |
| R10 | GET /health | ✓ implemented | `app.py:154 health` (200); `test_app.py:36` |
| R11 | README with setup/run | ✓ implemented | `README.md` Setup/Run/API sections |
| R12 | ≥3 unit/integration tests | ✓ implemented | 20 `test_*` fns; `test_coverage=0.98` |

## Build & Test

Scores read from `scores.json` (computed by retort's scorers during the run — not re-run here):

```text
test_coverage = 0.98   # build + all tests passed; 98% line coverage
defect_rate   = 1.0    # build + test succeeded
code_quality  = 0.7889 # lint/quality
maintainability = 1.0
idiomatic     = 0.86
token_efficiency = 0.0143
```

Skip scan (`grep` over `test_app.py`): 0 skips / xfails. All 20 tests are effective.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source: app.py) | 237 |
| Lines of code (tests: test_app.py) | 211 |
| Files (excl. artifacts/.db) | 17 (3 code/doc: app.py, test_app.py, README.md) |
| Dependencies | 1 runtime (flask), 2 dev (pytest, pytest-cov) |
| Tests total | 20 |
| Tests effective | 20 |
| Skip ratio | 0% |
| Build/test | pass (from scores.json) |

## Findings

All findings are info-level (enhancements beyond spec; no deductions):

1. [info] JSON error handlers for 400/404/405 beyond spec — `app.py:140-150`
2. [info] Dedicated `validate_book_payload` with `ValidationError`, year/isbn type checks — `app.py:81-121`
3. [info] PUT is a full replace (re-requires title/author) — `app.py:204-207`, acceptable REST semantics

## Reproduce

```bash
cd "experiments/adrianco/experiment-100-qwen4-35b/rest-api-crud-llamacpp/runs/agent=hermes-local_language=python_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                                   # stored build/test/lint scores
grep -cE '^def test_' test_app.py                 # 20 tests
grep -rEc 'pytest\.skip|@pytest\.mark\.skip|xfail' test_app.py   # 0 skips
# Optional re-run of tests (not needed — scores.json is authoritative):
python -m pytest test_app.py -v
```
