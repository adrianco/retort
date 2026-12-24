# Evaluation: effort=high language=python model=claude-opus-5-5 prompt=neutral · rep 1

## Summary

- **Factors:** language=python, model=claude-opus-5-5, prompt=neutral, effort=high
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list from `REQUIREMENTS.json`)
- **Tests:** 40 test functions, 0 skipped (40 effective); pass — `test_coverage=0.95`, `defect_rate=1.0` from `scores.json`
- **Build:** pass (not re-run — `defect_rate=1.0` ⇒ build+tests succeeded during scoring)
- **Lint:** pass — `code_quality=0.833` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info)

Scores read from `{run_dir}/scores.json` (inline-gate output); build/test/lint
were **not** re-run per the skill's "do not re-run the toolchain" rule.

## Requirements

Pinned checklist (`rest-api-crud/REQUIREMENTS.json`), used verbatim.

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `server.py:123 create_book` → `db.py:66 create`; `test_api.py:16 test_create_book` (201 + Location) |
| R2 | GET /books lists all books | ✓ implemented | `server.py:118 list_books` → `db.py:82 list`; `test_api.py:64 test_list_books` |
| R3 | GET /books ?author= filter | ✓ implemented | `server.py:120` reads `author`; `db.py:86` `casefold(author)=?`; `test_api.py:73 test_list_filter_by_author` (case-insensitive) |
| R4 | GET /books/{id} single book (404 if absent) | ✓ implemented | `server.py:128 get_book` → `_book_or_404` (`server.py:105`); 404 raised at `server.py:109` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `server.py:132 update_book` → `db.py:93 update`; partial-merge via `validation.py:75` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `server.py:141 delete_book` → `db.py:105 delete`; 204 on success, 404 otherwise |
| R7 | Data stored in SQLite | ✓ implemented | `db.py:5 import sqlite3`, `db.py:10 SCHEMA`, `db.py:43 sqlite3.connect` (file or `:memory:`) |
| R8 | JSON responses + appropriate status codes | ✓ implemented | `server.py:88 _send` (JSON), 201/200/204/400/404/405/413/500 across handlers and `_dispatch` |
| R9 | Validation: title and author required | ✓ implemented | `validation.py:91-92 _validate_required_text`; `test_api.py:28 test_create_requires_title_and_author` (400) |
| R10 | GET /health health check | ✓ implemented | `server.py:113 health` + `db.py:54 ping`; `test_api.py:8 test_health` |
| R11 | README with setup/run instructions | ✓ implemented | `README.md` — Setup, Running, env vars, tests, API sections |
| R12 | ≥ 3 unit/integration tests | ✓ implemented | 40 test functions across `tests/test_api.py` (24), `test_validation.py` (12), `test_db.py` (4); `test_coverage=0.95` |

No prompt-factor requirements: `prompt=neutral` maps to the neutral prompt (no
extra checkable instructions beyond "implement TASK.md").

## Build & Test

Not re-run (scores already computed and stored). From `scores.json`:

```text
defect_rate   = 1.0    # build + tests succeeded
test_coverage = 0.95   # coverage/pass-rate
code_quality  = 0.833
maintainability = 0.870
idiomatic     = 0.0    # scorer/cache artifact — see findings.jsonl
```

Skip scan (skill Step 5): `grep -rE "pytest\.skip|@pytest\.mark\.skip|xfail"` →
0 matches. No skipped/disabled tests.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source + tests) | 845 |
| Files (bookstore + tests, no `__pycache__`) | 10 |
| Runtime dependencies | 0 (stdlib only) |
| Dev dependencies | 2 (pytest, pytest-cov) |
| Tests total | 40 |
| Tests effective | 40 |
| Skip ratio | 0% |

## Findings

Top items (full list in `findings.jsonl`), all informational:

1. [info] Zero runtime dependencies — stdlib `http.server` + `sqlite3` (enhancement)
2. [info] Validation exceeds spec: year range, ISBN-10/13, 1 MiB body cap (enhancement)
3. [info] `idiomatic=0.0` in scores.json appears to be a scorer/empty-cache artifact, not a code defect

No requirement gaps, build/test failures, or skipped tests.

## Reproduce

```bash
cd "/Users/adriancockcroft/code/retort/experiments/adrianco/experiment-123-claude56-fractional/rest-api-crud/runs/effort=high_language=python_model=claude-opus-5-5_prompt=neutral/rep1"
cat scores.json                      # stored build/test/lint scores (not re-run)
cat ../../../REQUIREMENTS.json       # pinned 12-requirement checklist
grep -rhoE "def test_\w+" tests/     # 40 test functions
grep -rnE "pytest\.skip|@pytest\.mark\.skip|xfail" tests/   # 0 skips
# Optional live run: python -m pytest   (needs: pip install -r requirements-dev.txt)
```
