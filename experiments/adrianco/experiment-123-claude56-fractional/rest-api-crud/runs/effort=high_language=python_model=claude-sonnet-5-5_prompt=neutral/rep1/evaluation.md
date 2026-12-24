# Evaluation: effort=high language=python model=claude-sonnet-5-5 prompt=neutral · rep 1

## Summary

- **Factors:** language=python, model=claude-sonnet-5-5, prompt=neutral, effort=high
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`, R1–R12)
- **Tests:** 16 passed / 0 failed / 0 skipped (16 effective) — 10 test functions, one parametrized ×7
- **Build:** pass (import succeeds; `test_coverage=0.95`, `defect_rate=1.0` from `scores.json`)
- **Lint:** pass — `code_quality=0.7889` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 2 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 2 info)

Neutral prompt (`prompts/neutral.md`) prescribes no methodology and adds no checkable
instructions beyond "include tests", so there are no `P*` requirements — `REQUIREMENTS.json`
R1–R12 is the whole spec. Scores read from `scores.json` (inline gate); build/test/lint were
NOT re-run.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `books_api.py:89` `create`; `test_books_api.py:40` test_create_and_get |
| R2 | GET /books lists all books | ✓ implemented | `books_api.py:99` `list`; `test_books_api.py:68` |
| R3 | GET /books `?author=` filter | ✓ implemented | `books_api.py:102-104` (case-insensitive); `test_books_api.py:74` |
| R4 | GET /books/{id} single book (404 if absent) | ✓ implemented | `books_api.py:110` `get`, 404 at :114; `test_books_api.py:96` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `books_api.py:117` `update`, 404 at :128; `test_books_api.py:79` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `books_api.py:132` `delete`; `test_books_api.py:88` |
| R7 | Data stored in SQLite | ✓ implemented | `books_api.py:4,12-20,78` sqlite3 + schema; `test_books_api.py:103` persistence test |
| R8 | JSON responses + appropriate status codes | ✓ implemented | `books_api.py:167-172` json.dumps + `STATUS_TEXT`; 201/200/204/404/405/422 exercised |
| R9 | Validation: title and author required | ✓ implemented | `books_api.py:42-48` `validate`; `test_books_api.py:56` test_create_validation (rejects with 422; see finding enh-2) |
| R10 | GET /health health check | ✓ implemented | `books_api.py:84` `health`; `test_books_api.py:36` test_health |
| R11 | README.md with setup/run instructions | ✓ implemented | `README.md` — Setup, Run, Endpoints, Tests sections |
| R12 | ≥3 unit/integration tests | ✓ implemented | `test_books_api.py` 10 functions / 16 cases; `test_coverage=0.95` |

## Build & Test

Not re-run — stored scores used per skill policy:

```text
scores.json: test_coverage=0.95  defect_rate=1.0  code_quality=0.7889
             maintainability=0.9386  idiomatic=0.72  token_efficiency=0.0635
# test_coverage=0.95 (>0) and defect_rate=1.0 ⇒ build succeeded and all tests passed.
```

```text
grep "pytest.skip|@pytest.mark.skip|xfail" test_books_api.py  → 0 skips
10 test functions; test_create_validation parametrized over 7 payloads ⇒ 16 effective cases.
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 345 (books_api.py 235 + test_books_api.py 110) |
| Files | 3 source (books_api.py, test_books_api.py, README.md) |
| Dependencies | 0 runtime (stdlib only); pytest for tests |
| Tests total | 16 (10 functions, one ×7 parametrized) |
| Tests effective | 16 |
| Skip ratio | 0% |
| Build duration | n/a (scores read from scores.json) |

## Findings

Top findings (full list in `findings.jsonl`):

1. [info] Hardening beyond spec — 405 `Allow` header, 413 body cap, 422/400 error separation (`books_api.py:156,205,66,213`)
2. [info] Validation returns 422 rather than 400 for field errors; semantically correct, R9 still satisfied (`books_api.py:66`)

No requirement is missing or partial; no build/test failures; no skipped or disabled tests.

## Reproduce

```bash
cd "experiments/adrianco/experiment-123-claude56-fractional/rest-api-crud/runs/effort=high_language=python_model=claude-sonnet-5-5_prompt=neutral/rep1"
cat scores.json                                   # stored build/test/lint scores
cat ../../../REQUIREMENTS.json                    # pinned R1–R12 checklist
grep -nE "pytest\.skip|@pytest\.mark\.skip|xfail" test_books_api.py   # 0 skips
wc -l books_api.py test_books_api.py              # source LOC
# To re-run tests manually (not required): python -m pytest -v
```
