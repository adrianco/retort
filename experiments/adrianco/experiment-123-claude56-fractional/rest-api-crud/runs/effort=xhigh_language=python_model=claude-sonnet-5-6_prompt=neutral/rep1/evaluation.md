# Evaluation: effort=xhigh language=python model=claude-sonnet-5-6 prompt=neutral · rep 1

## Summary

- **Factors:** language=python, model=claude-sonnet-5-6, prompt=neutral, effort=xhigh
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`, R1–R12)
- **Tests:** all passed / 0 failed / 0 skipped (19 test functions, several parametrized) — `test_coverage=0.95`, `defect_rate=1.0` from `scores.json`
- **Build:** pass — not re-run (read from `scores.json`: `defect_rate=1.0` ⇒ build + tests passed)
- **Lint:** pass — `code_quality=0.8333` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 4 info)

The `neutral` prompt factor prescribes no methodology, so it adds no checkable `P*` requirements beyond R12 (tests), which is satisfied.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `app.py:130 create_book` → `db.py:48 create`; `test_app.py:94 test_create_then_get` |
| R2 | GET /books lists all books | ✓ implemented | `app.py:135 list_books` → `db.py:57 list`; `test_app.py:110` |
| R3 | GET /books supports ?author= filter | ✓ implemented | `app.py:137` + `db.py:60-62`; `test_app.py:110,125,131` |
| R4 | GET /books/{id} returns one book (404 if absent) | ✓ implemented | `app.py:140 get_book`; `test_app.py:178 missing→404` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `app.py:146 update_book` → `db.py:76 update`; `test_app.py:137` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `app.py:155 delete_book` → `db.py:86 delete`; `test_app.py:163` |
| R7 | Data stored in SQLite | ✓ implemented | `db.py:3 sqlite3`, `db.py:6-14 schema`; `test_app.py:252 persistence` |
| R8 | JSON responses + appropriate status codes | ✓ implemented | `app.py:79-88` JSON encode; 201/200/204/400/404/405/413/500 used throughout |
| R9 | Validation: title and author required | ✓ implemented | `validation.py:37-48`; `test_app.py:205-227 invalid books` |
| R10 | GET /health endpoint | ✓ implemented | `app.py:122 health`; `test_app.py:80,87` (ok + 503 unavailable) |
| R11 | README with setup and run instructions | ✓ implemented | `README.md:7-29` setup/run + test instructions |
| R12 | At least 3 unit/integration tests | ✓ implemented | `test_app.py` 19 test functions; `test_coverage=0.95` |

## Build & Test

Not re-run — scores read from `scores.json` (inline-gate archive):

```text
scores.json
test_coverage=0.95   (build + all tests passed; 95% line coverage)
defect_rate=1.0      (build + test succeeded)
code_quality=0.8333
maintainability=0.9280
idiomatic=0.9
```

Skip scan (`grep -rE "pytest\.skip|@pytest\.mark\.skip|xfail"`): **0** — no skipped or xfail tests, so effective tests = all tests.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only, non-blank) | 306 (app 136, db 77, validation 58, server 35) |
| Lines of code (tests) | 223 |
| Files (excl. artifacts/.coverage) | 15 |
| Dependencies | 1 dev (`pytest>=8`), 0 runtime |
| Test functions | 19 (several parametrized) |
| Tests skipped | 0 |
| Skip ratio | 0% |
| Line coverage | 95% |

## Findings

All findings are informational (no deductions); full list in `findings.jsonl`:

1. [info] Zero-dependency stdlib implementation (wsgiref + sqlite3)
2. [info] Unicode-correct, injection-safe case-insensitive author filter
3. [info] Request hardening beyond spec: 1 MiB body cap + surrogate rejection
4. [info] Line coverage 0.95 (a few defensive branches unexercised)

## Reproduce

```bash
cd "experiments/adrianco/experiment-123-claude56-fractional/rest-api-crud/runs/effort=xhigh_language=python_model=claude-sonnet-5-6_prompt=neutral/rep1"
cat scores.json                      # stored build/test/lint scores (not re-run)
grep -rE "pytest\.skip|@pytest\.mark\.skip|xfail" . --include="*.py" | wc -l   # skip scan → 0
# optional full re-run (not required; scores already stored):
python3 -m venv venv && venv/bin/pip install -r requirements-dev.txt && venv/bin/python -m pytest
```
