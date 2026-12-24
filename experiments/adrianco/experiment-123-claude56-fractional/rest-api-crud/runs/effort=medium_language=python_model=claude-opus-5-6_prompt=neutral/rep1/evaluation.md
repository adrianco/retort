# Evaluation: rest-api-crud / effort=medium language=python model=claude-opus-5-6 prompt=neutral · rep 1

## Summary

- **Factors:** language=python, model=claude-opus-5-6, effort=medium, prompt=neutral (agent/framework=unknown)
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 13 test functions (several parametrized), 0 skipped — all pass (test_coverage=0.99, defect_rate=1.0 from `scores.json`)
- **Build:** pass — not re-run (test_coverage=0.99 ⇒ imports + tests executed)
- **Lint:** code_quality=0.7889 from `scores.json` (not re-run)
- **Architecture:** see [`summary/index.md`](summary/index.md)
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 4 info)

Scores read from `scores.json` (inline gate output): code_quality=0.7889,
test_coverage=0.99, defect_rate=1.0, maintainability=1.0, idiomatic=0.85,
token_efficiency=0.0473. No build/test/lint re-run per skill policy.

## Requirements

Checklist is the pinned `rest-api-crud/REQUIREMENTS.json` (12 items, fixed denominator).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `app.py:139` create_book → INSERT; `test_app.py:39` |
| R2 | GET /books lists all books | ✓ implemented | `app.py:153` list_books; `test_app.py:105` |
| R3 | GET /books supports ?author= filter | ✓ implemented | `app.py:155-159` instr(casefold); `test_app.py:116-121` |
| R4 | GET /books/{id} single book (404 if absent) | ✓ implemented | `app.py:162` get_book + not_found; `test_app.py:149` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `app.py:169` update_book; `test_app.py:124` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `app.py:183` delete_book → 204; `test_app.py:138` |
| R7 | Data stored in SQLite | ✓ implemented | `app.py:4,30-36,105-110` sqlite3 + SCHEMA; `test_app.py:164` persists across restarts |
| R8 | JSON responses + appropriate status codes | ✓ implemented | `app.py:112-128,151,167,190` 201/200/404/400/204/405/415 |
| R9 | Validation: title and author required | ✓ implemented | `app.py:50-63,83-92` _check_text required; `test_app.py:57-88` |
| R10 | GET /health health check | ✓ implemented | `app.py:130-137` health (200/503); `test_app.py:26,32` |
| R11 | README.md with setup & run instructions | ✓ implemented | `README.md` Setup/Run/Test/Endpoints sections |
| R12 | At least 3 unit/integration tests | ✓ implemented | `test_app.py` 13 test functions; test_coverage=0.99 |

No prompt-factor requirements (`prompt=neutral`; no `prompts/neutral.md` adds checkable constraints beyond TASK.md).

## Build & Test

Not re-run — stored scores stand in (skill step 2):

```text
scores.json: test_coverage=0.99  defect_rate=1.0   → build + tests pass
             code_quality=0.7889  maintainability=1.0  idiomatic=0.85
```

Test suite: `test_app.py` — 13 `def test_` functions, several parametrized
(e.g. 11 invalid-field cases, 3 bad-body cases, 3 unknown-id cases), 0 skips.
Covers health (ok + broken-DB 503), create/get, required-only create, validation
(missing/blank/type/Unicode/year bounds), malformed bodies (400/415), list +
author filter (case-insensitive, SQL-injection probe), update-replaces, delete,
unknown-id 404s, 405 JSON, and cross-restart persistence.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 199 (app.py) + 166 (test_app.py) = 365 |
| Files (excl. caches/artifacts) | 8 tracked (app.py, test_app.py, README.md, requirements*.txt, stack.json, TASK.md, .gitignore) |
| Dependencies | 1 runtime (flask), +1 dev (pytest) |
| Tests total (def test_) | 13 (parametrization expands to ~40 cases) |
| Tests effective (passed+failed) | all; 0 skipped |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

All 4 findings are `info`-level enhancements (beyond spec); none are defects:

1. [info] Health check probes the database and returns 503 on failure (`app.py:130-137`)
2. [info] Unicode-aware, case-insensitive substring author filter (`app.py:34,157`)
3. [info] Parameterized queries with an SQL-injection regression test (`test_app.py:120`)
4. [info] Consistent JSON error bodies for 400/404/405/415 + oversized-id guard (`app.py:112-128`)

## Reproduce

```bash
cd "experiments/adrianco/experiment-123-claude56-fractional/rest-api-crud/runs/effort=medium_language=python_model=claude-opus-5-6_prompt=neutral/rep1"
cat scores.json                 # stored build/test/lint scores (not re-run)
cat ../../REQUIREMENTS.json      # pinned 12-item checklist
grep -cE '^def test_' test_app.py
grep -rE 'pytest\.skip|@pytest\.mark\.skip|xfail' test_app.py | wc -l   # 0
# Optional live re-run: python -m pytest
```
