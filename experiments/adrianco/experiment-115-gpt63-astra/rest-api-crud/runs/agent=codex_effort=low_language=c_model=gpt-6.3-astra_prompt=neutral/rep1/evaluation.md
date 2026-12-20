# Evaluation: agent=codex effort=low language=c model=gpt-6.3-astra prompt=neutral · rep 1

## Summary

- **Factors:** language=c, model=gpt-6.3-astra, agent=codex, effort=low, prompt=neutral
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing
- **Tests:** 4 passed / 0 failed / 0 skipped (4 effective)
- **Build:** pass — from `test_coverage=1.0` (scores.json)
- **Lint:** pass — `code_quality=0.78` (scores.json); builds `-Wall -Wextra -std=c11`
- **Architecture:** see `summary/index.md`
- **Findings:** 2 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 2 info)

Scores are read from `scores.json` (inline gate output); build/tests/lint were **not** re-run.
`test_coverage=1.0 ⇒ build + all tests passed`. The pinned `REQUIREMENTS.json` (R1–R12) is the
checklist. The `neutral` prompt adds no extra checkable requirement (it only says "include tests",
already covered by R12), so there are no `P*` items.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `books.c:95` INSERT…RETURNING; `bind_book` binds 4 fields; `test_books.py:45` |
| R2 | GET /books lists all books | ✓ implemented | `books.c:102-103` SELECT…ORDER BY id; `test_books.py:60` |
| R3 | GET /books ?author= filter | ✓ implemented | `books.c:103,114-115` `WHERE ?1 IS NULL OR author=?1`; `test_books.py:61-62` |
| R4 | GET /books/{id} (404 if absent) | ✓ implemented | `books.c:84-88,102,130,134` id parse + `missing`→404; `test_books.py:48,53-54` |
| R5 | PUT /books/{id} updates | ✓ implemented | `books.c:98` UPDATE…RETURNING; `test_books.py:50` |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `books.c:100` DELETE…RETURNING; `test_books.py:52` |
| R7 | Data stored in SQLite | ✓ implemented | `books.c:187-194` sqlite3_open + CREATE TABLE; `test_restart` confirms durability |
| R8 | JSON responses + correct status codes | ✓ implemented | `books.c:28` JSON content-type; 201/200/400/404/405/413/500 across `route`/`handle` |
| R9 | Validation: title & author required | ✓ implemented | `books.c:34-41,53` `valid_text(...,1)`; `test_books.py:64-67` 400 cases |
| R10 | GET /health | ✓ implemented | `books.c:80-81` returns `{"status":"ok"}`; `test_books.py:32` |
| R11 | README with setup & run instructions | ✓ implemented | `README.md` deps, macOS/Debian setup, `make`/`./books`, curl examples |
| R12 | ≥3 unit/integration tests | ✓ implemented | `test_books.py` 4 tests; `test_coverage=1.0` |

## Build & Test

Not re-run — stored scores used (per skill step 2):

```text
scores.json: test_coverage=1.0  defect_rate=1.0  code_quality=0.78
             maintainability=0.67  idiomatic=0.60  token_efficiency=0.023
# test_coverage=1.0 ⇒ `make test` built books + books_test and all 4 unittest cases passed.
```

Skip scan (`test_books.py`): 0 skips / xfails — all 4 tests are effective.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source: books.c + test_books.py) | 289 |
| Deliverable files (books.c, test_books.py, Makefile, README.md) | 4 |
| Dependencies (libmicrohttpd, json-c, sqlite3) | 3 |
| Tests total | 4 |
| Tests effective | 4 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

Top findings (full list in `findings.jsonl`):

1. [info] `?author=` filter is exact and case-sensitive — within spec (R3 satisfied), documented in README.
2. [info] Tests exceed the 3-test minimum and include a restart/durability test — surfaced as a strength.

No critical/high/medium/low findings. All 12 requirements implemented; tests pass with no skips.

## Reproduce

```bash
cd "experiments/adrianco/experiment-115-gpt63-astra/rest-api-crud/runs/agent=codex_effort=low_language=c_model=gpt-6.3-astra_prompt=neutral/rep1"
cat scores.json                      # stored mechanical scores (build/test/lint); not re-run
cat ../../../REQUIREMENTS.json        # pinned R1–R12 checklist
grep -cE "def test_" test_books.py    # 4 tests
grep -rE "unittest\.skip|expectedFailure" test_books.py | wc -l   # 0 skips
# Optional full rebuild (needs libmicrohttpd, json-c, sqlite3): make test
```
