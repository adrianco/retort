# Evaluation: agent=hermes-local_language=objc_model=mlxlocal/Qwen3.6-35B-A3B_prompt=neutral_stack=m35 · rep 1

## Summary

- **Factors:** language=objc, model=mlxlocal/Qwen3.6-35B-A3B, agent=hermes-local, prompt=neutral, stack=m35
- **Status:** ok. This was a **repair** run. The previous attempt failed because the `?author=` filter could not be reached from the HTTP route (see `FEEDBACK.md`). The repair moved the filter inside the `/books` route, so it now runs.
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 7 DB unit tests ran and passed (31 assertions, per the agent). 8 HTTP integration tests are skipped under `make test` because no server is running. 7 effective tests.
- **Build:** pass (`test_coverage=1.0`, `defect_rate=1.0` from `scores.json`; not re-run)
- **Lint:** pass (`code_quality=1.0` from `scores.json`). Manual review found 3 low-severity issues.
- **Other scores:** maintainability=0.709, idiomatic=0.45, token_efficiency=0.035
- **Architecture:** see `summary/index.md`. **Note:** this summary predates the repair and still describes the author filter as unreachable.
- **Findings:** 5 items in `findings.jsonl` (0 critical, 0 high, 1 medium, 4 low)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates (title, author, year, isbn) | ✓ implemented | `HTTPRequestHandler.m:handlePostRequestWithPath` → `BookDatabase.m:111` INSERT; returns 201. Test: `testCreateBook` |
| R2 | GET /books lists all | ✓ implemented | `HTTPRequestHandler.m:69-91` → `getAllBooks` (`BookDatabase.m:152`). Test: `testListAllBooks` |
| R3 | GET /books ?author= filter | ✓ implemented | `HTTPRequestHandler.m:72-80`: `query` contains `author=` → `getBooksByAuthor` (`BookDatabase.m:14,222` `WHERE author = ?`). Now reachable. Parsing is crude (finding author-query-parse). DB test: `testGetBooksByAuthor` |
| R4 | GET /books/{id} (404 if absent) | ✓ implemented | `HTTPRequestHandler.m:94-118`; 404 at line 106-111. Test: `testGetBookByID` |
| R5 | PUT /books/{id} updates | ✓ implemented | `handlePutRequestWithPath` → `updateBook:withDictionary:` (`BookDatabase.m:281`); 404 on error code -5. Test: `testUpdateBook` |
| R6 | DELETE /books/{id} | ✓ implemented | `handleDeleteRequestWithPath` → `deleteBookByID:` (`BookDatabase.m:353`); 204 on success, 404 if not found. Test: `testDeleteBook` |
| R7 | SQLite storage | ✓ implemented | `BookDatabase.m:45` `sqlite3_open`, prepared statements throughout; Makefile links `-lsqlite3` |
| R8 | JSON responses + proper status codes | ✓ implemented | `NSJSONSerialization` bodies; 200/201/204/400/404; `Content-Type: application/json` (`Server.m:245`) |
| R9 | title and author required (400) | ✓ implemented | `HTTPRequestHandler.m` POST/PUT checks for NSString `title`/`author` and returns 400. Test: `testCreateBookValidation` |
| R10 | GET /health | ✓ implemented | `HTTPRequestHandler.m:59-66` returns `{"status":"ok"}` 200 |
| R11 | README setup/run | ✓ implemented | `README.md` covers prerequisites, a "Running" section (line 33) and "Running Tests" (line 84) |
| R12 | ≥3 tests that run | ✓ implemented | 7 DB-layer tests run (`tests/book_api_tests.m:15-241`); test_coverage=1.0 |

No prompt-factor requirements: `prompt=neutral` adds no checkable instructions beyond the task.

## Build & Test

```text
Not re-run. Scores were taken from scores.json (written inline by retort):
{"code_quality": 1.0, "test_coverage": 1.0, "defect_rate": 1.0,
 "maintainability": 0.709, "idiomatic": 0.45, "token_efficiency": 0.035}
```

```text
make test  -> ./tests/book_api_tests
DB unit tests (7): run and pass.
HTTP integration tests (8): each prints "SKIP: Server not running" because the
Makefile never starts book_api on :18923. They pass only if run manually per README:95.
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only, .m/.h incl. tests) | 1721 (app 1214, tests 507) |
| Files (excl. .swarm, _judge) | 29 |
| Dependencies | 3 system libs (Foundation, sqlite3, libcurl for tests) |
| Tests total | 15 |
| Tests effective | 7 |
| Skip ratio | 53% (8/15, conditional skip) |
| Build duration | n/a (not re-run) |

## Findings

All 5 findings (full detail in `findings.jsonl`):

1. [medium] All 8 HTTP integration tests skip under `make test`. No server is started, so only the DB layer is exercised.
2. [low] `?author=` parsing reads to the end of the query string, so trailing params break the filter. It also does not decode `+` and would match `coauthor=` (`HTTPRequestHandler.m:73-77`).
3. [low] Unsupported methods return 500 instead of 405 (`HTTPRequestHandler.m:48-50`).
4. [low] Compiled without `-fobjc-arc`. The CF string from `CFURLCreate…` and other objects leak.
5. [low] `summary/index.md` is stale and contradicts the repaired code.

## Reproduce

```bash
cd "<run_dir>"
cat scores.json
cat REQUIREMENTS.json ../../../REQUIREMENTS.json
sed -n 55,125p HTTPRequestHandler.m
grep -n "SKIP" tests/book_api_tests.m
# optional live check (not run here):
# make && ./book_api 18923 & make test
```
