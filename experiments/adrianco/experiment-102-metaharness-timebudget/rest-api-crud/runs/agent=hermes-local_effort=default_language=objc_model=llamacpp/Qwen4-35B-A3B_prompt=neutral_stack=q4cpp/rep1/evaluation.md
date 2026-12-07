# Evaluation: objc · hermes-local · Qwen4-35B-A3B (q4cpp) · prompt=neutral · rep 1

## Summary

- **Factors:** language=objc, model=llamacpp/Qwen4-35B-A3B, agent=hermes-local, stack=q4cpp, prompt=neutral, effort=default
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 151 checks across 6 suites passed / 0 failed / 0 skipped (151 effective)
- **Build:** pass (test_coverage=1.0 from scores.json ⇒ build + all tests ran)
- **Lint:** pass (code_quality=1.0 from scores.json; compiles warning-free under `-Wall -Wextra`)
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (all info — beyond-spec enhancements; 0 critical/high/medium/low)

The neutral prompt factor prescribes no methodology, so it adds no checkable `P*` requirements; TASK.md (via the pinned list) is the whole spec.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `BookAPI.m:114 createBook` → `BookStore.m:264 createBookFromJSON` (INSERT, 201 + Location) |
| R2 | GET /books lists all books | ✓ implemented | `BookAPI.m:99 listBooks` → `BookStore.m:301 allBooks` |
| R3 | GET /books supports ?author= filter | ✓ implemented | `BookAPI.m:100-105`; `BookStore.m:306 booksFilteredByAuthor` (case-insensitive, LIKE-escaped) |
| R4 | GET /books/{id} returns one book (404 if absent) | ✓ implemented | `BookAPI.m:130 getBook` → `BookStore.m:324 bookWithIdentifier`; 404 at `BookAPI.m:133` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `BookAPI.m:139 updateBook` → `BookStore.m:333 updateBookFromJSON` (full-replace, 404/400) |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `BookAPI.m:160 deleteBook` → `BookStore.m:374 deleteBookWithIdentifier`; 204/404 |
| R7 | Data stored in SQLite | ✓ implemented | `BookStore.m:11 #import <sqlite3.h>`, `:69 CREATE TABLE books`, prepared statements |
| R8 | JSON responses with appropriate HTTP status codes | ✓ implemented | `BookAPI.m:189 sendJSONResponse`; 201/200/204/400/404/405 across handlers |
| R9 | Validation: title and author required | ✓ implemented | `BookStore.m:159 validatedFieldsFromJSON` rejects missing/blank title/author (400); tested `Tests.m:202-206` |
| R10 | GET /health health-check endpoint | ✓ implemented | `BookAPI.m:49-55` → 200 `{"status":"ok"}` |
| R11 | README.md with setup and run instructions | ✓ implemented | `README.md` — Requirements/Build/Run/Endpoints sections |
| R12 | At least 3 unit/integration tests | ✓ implemented | `Tests/Tests.m` — 6 suites, 151 checks (test_coverage=1.0) |

## Build & Test

Build/test were **not re-run** — stored mechanical scores from `scores.json` stand in:

```text
scores.json: {"code_quality": 1.0, "test_coverage": 1.0, "defect_rate": 1.0,
              "maintainability": 0.7477, "idiomatic": 1.0, "token_efficiency": 0.0105}
```

Agent's own captured run (`_agent_stdout.log`): `make test` → **151 checks, 0 failures, exit 0** across the 6 suites, plus a live curl smoke test against the running binary. test_coverage=1.0 confirms the build compiled and every test executed.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source + tests, .h/.m) | 1956 |
| Files (excl. build artifacts) | 23 |
| Dependencies | 0 third-party (Foundation + libsqlite3, system) |
| Tests total (checks) | 151 |
| Tests effective | 151 |
| Skip ratio | 0% |
| API calls (agent) | 28 (+1 aux) |
| Tokens (total) | 2,683,288 |

## Findings

No deficiency findings. Top items (all info, full list in `findings.jsonl`):

1. [info] 405 Method Not Allowed with `Allow` header for known paths
2. [info] Author filter escapes LIKE wildcards so `%`/`_` match literally
3. [info] Full HTTP integration tested over real sockets (ephemeral port + NSURLSession)
4. [info] Concurrency-safe store via `NSLock` around all SQLite access

## Reproduce

```bash
cd "experiments/adrianco/experiment-102-metaharness-timebudget/rest-api-crud/runs/agent=hermes-local_effort=default_language=objc_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                       # stored mechanical scores (no re-run)
cat ../../../REQUIREMENTS.json         # pinned 12-requirement checklist
make clean && make all && make test    # rebuild + run suite (151 checks) if re-verifying
```
