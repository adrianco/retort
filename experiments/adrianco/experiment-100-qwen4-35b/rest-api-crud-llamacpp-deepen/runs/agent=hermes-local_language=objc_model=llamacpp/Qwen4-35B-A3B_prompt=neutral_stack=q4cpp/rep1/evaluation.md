# Evaluation: agent=hermes-local language=objc model=llamacpp/Qwen4-35B-A3B prompt=neutral stack=q4cpp · rep 1

## Summary

- **Factors:** language=objc, model=llamacpp/Qwen4-35B-A3B, agent=hermes-local, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 13 passed / 0 failed / 0 skipped (13 effective)
- **Build:** pass — `test_coverage=1.0` from `scores.json` (build + all tests passed; not re-run)
- **Lint:** pass — `code_quality=1.0` from `scores.json`; Makefile compiles with `-Wall -Wextra` and the agent reports warning-free
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 2 info)

Mechanical scores (`scores.json`, authoritative — run evaluated inline, not yet in retort.db):
`test_coverage=1.0`, `defect_rate=1.0`, `code_quality=1.0`, `maintainability=0.683`, `idiomatic=0.6`, `token_efficiency=0.0061`.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `BookRouter.m:86 handleCreateBook` → `BookStore.m:234 createBook:`; integration test `TestCreateBookEndpoint` (201) |
| R2 | GET /books lists all books | ✓ implemented | `BookRouter.m:79 handleListBooks` → `BookStore.m:117 allBooks`; `TestListAndFilterBooks` |
| R3 | GET /books supports ?author= filter | ✓ implemented | `BookRouter.m:80` reads `query[@"author"]` → `BookStore.m:122 booksFilteredByAuthor:` (LIKE); `TestListAndFilterBooks` asserts filtered count |
| R4 | GET /books/{id} returns one book (404 if absent) | ✓ implemented | `BookRouter.m:112 handleGetBook` + `sendNotFound`; `TestGetBookById` (200 + 404) |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `BookRouter.m:127 handleUpdateBook` → `BookStore.m:276 updateBook:withId:`; `TestUpdateBookEndpoint` (200/400/404) |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `BookRouter.m:165 handleDeleteBook` → `BookStore.m:326 deleteBookWithId:`; `TestDeleteBookEndpoint` (204 + 404) |
| R7 | Data stored in SQLite | ✓ implemented | `BookStore.m:30 sqlite3_open`, schema `BookStore.m:37-44`, bound-param CRUD |
| R8 | JSON responses with appropriate status codes | ✓ implemented | `HTTPResponse jsonResponseWithStatus:`; 201/200/204/400/404/405/500 across router + server |
| R9 | Input validation: title and author required | ✓ implemented | `BookStore.m:161-177 validatedValuesFromPayload` rejects missing/blank title/author (400); `TestStoreValidation*`, `TestCreateBookValidationErrors` |
| R10 | GET /health health-check | ✓ implemented | `BookRouter.m:73 handleHealthCheck` → `{"status":"ok"}`; `TestHealthEndpoint` |
| R11 | README.md with setup and run instructions | ✓ implemented | `README.md` — Requirements/Build/Run/Endpoints/Examples/Design notes |
| R12 | At least 3 unit/integration tests | ✓ implemented | `tests/BookAPITests.m` — 13 tests; `test_coverage=1.0` |

Prompt factor `neutral` adds no checkable requirement beyond "include tests" (satisfied by R12).

## Build & Test

Not re-run — stored mechanical scores are authoritative per the evaluate-run skill.

```text
scores.json: {"test_coverage": 1.0, "defect_rate": 1.0, "code_quality": 1.0, ...}
# test_coverage == 1.0 ⇒ `make test` built and ran all tests, all passed.
```

```text
make test  (per _agent_stdout.log)
13 tests run, 0 failed  — 4 unit (BookStore) + 9 integration (real server, ephemeral port)
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 1,155 (src/*.m + src/*.h) |
| Lines of code (tests) | 441 |
| Files (source + tests + build) | 10 |
| Dependencies | 0 third-party (Foundation + libsqlite3, system) |
| Tests total | 13 |
| Tests effective | 13 |
| Skip ratio | 0% |
| API calls (agent) | 47 |
| Tokens (total) | 4,001,397 |

## Findings

Top findings (full list in `findings.jsonl`):

1. [low] F1 — Author filter LIKE has no ESCAPE clause; `%`/`_` in the filter act as wildcards (`BookStore.m:129`).
2. [info] F2 — `?author=` is a case-insensitive substring match, not exact (reasonable interpretation; documented).
3. [info] F3 — Hand-written threaded HTTP server with 405 handling and wildcard routing, beyond task scope (enhancement).

No critical/high/medium findings. All 12 requirements implemented, tests pass, build clean.

## Reproduce

```bash
cd "experiments/adrianco/experiment-100-qwen4-35b/rest-api-crud-llamacpp-deepen/runs/agent=hermes-local_language=objc_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                                  # authoritative mechanical scores
cat ../../../../REQUIREMENTS.json                # pinned 12-requirement checklist
grep -cE "RUN_TEST\(" tests/BookAPITests.m       # 14 (1 macro def + 13 cases)
grep -rnE "XCTSkip|#if 0|DISABLED_" . --include="*.m"   # 0 skips
# Optional full rebuild (NOT run during eval): make test
```
