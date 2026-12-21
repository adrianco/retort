# Evaluation: agent=hermes-local language=c model=llamacpp/Muse-Glimmer-1.5-30B prompt=neutral stack=q4cpp · rep 1

## Summary

- **Factors:** language=c, model=llamacpp/Muse-Glimmer-1.5-30B, agent=hermes-local, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list `REQUIREMENTS.json`)
- **Tests:** 21 passed / 0 failed / 0 skipped (21 effective) — from `test_coverage=1.0`; `test_api.py` is a single integration run with 21 `check()` assertions
- **Build:** pass — from `scores.json` (`test_coverage=1.0` ⇒ `make` built `book_api` and the test binary ran)
- **Lint:** pass — `code_quality=0.78` (clean `-Wall -Wextra -O2` build; no linter re-run)
- **Architecture:** `run-summary` skill unavailable in this session — see inline note below
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 2 low, 1 info)

Scores read from `{run_dir}/scores.json` (inline gate output; DB not re-queried):
`test_coverage=1.0`, `defect_rate=1.0`, `code_quality=0.778`, `maintainability=0.667`, `idiomatic=0.45`, `token_efficiency=0.020`.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `book_api.c:410` POST branch → `parse_book` + `db_insert`; `book_api.c:230`; test `POST /books 201` |
| R2 | GET /books lists all books | ✓ implemented | `book_api.c:324 handle_list` SELECT all; test `GET /books lists 2` |
| R3 | GET /books supports ?author= filter | ✓ implemented | `book_api.c:330-338` `WHERE author LIKE ?`; test `GET /books?author filter` (substring match, see F1) |
| R4 | GET /books/{id} returns a single book (404 if absent) | ✓ implemented | `book_api.c:429 db_get`; 404 at `:431`; tests `GET /books/{id}`, `GET missing book 404` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `book_api.c:433 db_update`; 404/400 handled `:438-441`; test `PUT /books/{id} 200` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `book_api.c:446 db_delete` → 204; test `DELETE /books/{id} 204` |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `book_api.c:9 #include <sqlite3.h>`, `:192 db_init` CREATE TABLE books; persistence confirmed by `GET after PUT` test |
| R8 | JSON responses with appropriate HTTP status codes | ✓ implemented | `book_api.c:290` Content-Type application/json; `reason()` maps 200/201/204/400/404/405/500 |
| R9 | Input validation: title and author required | ✓ implemented | `book_api.c:307 parse_book` rejects empty/missing title/author (400); tests `POST missing title/author/empty title 400` |
| R10 | GET /health endpoint | ✓ implemented | `book_api.c:405` returns `{"status":"ok"}`; test `GET /health 200 ok` |
| R11 | README.md with setup and run instructions | ✓ implemented | `README.md` — requirements, `make`/`make run`/`make test`, env vars, curl examples |
| R12 | At least 3 unit/integration tests | ✓ implemented | `test_api.py` — 21 `check()` assertions across health/CRUD/filter/validation/404/405; `test_coverage=1.0` |

## Build & Test

Not re-run — scores read from `scores.json` (inline eval gate), per skill step 2.

```text
make            # cc -std=c11 -Wall -Wextra -O2 ... -o book_api book_api.c -lsqlite3 -lpthread
# test_coverage=1.0 ⇒ build succeeded and ./book_api binary present (53592 bytes)
```

```text
make test       # python3 test_api.py  — starts server on ephemeral port + temp SQLite DB
# 21 check() assertions, 0 skips; test_coverage=1.0 ⇒ all passed ("All tests passed")
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 490 (`book_api.c`) + 32 (`Makefile`) |
| Test LOC | 140 (`test_api.py`) |
| Files | 14 (excludes compiled `book_api`) |
| Dependencies | sqlite3, pthread (system libs; no package manifest) |
| Tests total | 21 assertions |
| Tests effective | 21 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

Full list in `findings.jsonl` (no critical/high/medium):

1. [low] F1 — `?author=` filter uses substring `LIKE '%..%'` match rather than exact; a reasonable superset of the spec.
2. [low] F2 — fixed 64KB request buffer silently drops oversized requests (`book_api.c:369-386`); fine for small JSON payloads.
3. [info] F3 — `malloc` returns not NULL-checked in the request path (`book_api.c:369`, `:388`).

No requirement is missing or partial; no tests are skipped. This is a clean pass.

## Architecture

`run-summary` skill is not available in this session, so `summary/` was not generated.
The implementation is a single-file C server (`book_api.c`): a POSIX-socket HTTP
server with one detached pthread per connection, a hand-rolled flat-JSON parser,
and SQLite for persistence behind a global mutex. Routing is a path/method
dispatch in `client_thread`.

## Reproduce

```bash
cd "experiments/adrianco/experiment-117-muse-rep2-effort/rep2/runs/agent=hermes-local_language=c_model=llamacpp/Muse-Glimmer-1.5-30B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                      # stored mechanical scores (test_coverage=1.0)
cat ../../../../REQUIREMENTS.json    # pinned 12-requirement checklist
grep -c 'check(' test_api.py         # test assertion count
# build/test NOT re-run — scores.json is authoritative (skill step 2)
```
