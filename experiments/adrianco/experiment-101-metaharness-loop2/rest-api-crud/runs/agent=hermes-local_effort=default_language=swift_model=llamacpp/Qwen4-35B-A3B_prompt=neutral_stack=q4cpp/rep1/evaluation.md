# Evaluation: rest-api-crud · swift · Qwen4-35B-A3B (q4cpp) · rep 1

## Summary

- **Factors:** language=swift, agent=hermes-local, model=llamacpp/Qwen4-35B-A3B, prompt=neutral, stack=q4cpp, effort=default
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing
- **Tests:** 36 passed / 0 failed / 0 skipped (36 effective) — `test_coverage=1.0` from scores.json (build + all tests pass)
- **Build:** pass (via `test_coverage=1.0`; not re-run)
- **Lint:** n/a — `code_quality=0.833` from scores.json
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 4 info)

## Requirements

Pinned checklist from `REQUIREMENTS.json` (constant denominator = 12).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `BookRouter.swift` POST → `BookStore.create`; `BookRouterTests.testCreateBookReturns201AndLocation` |
| R2 | GET /books lists all books | ✓ implemented | `BookRouter.booksCollection` GET → `BookStore.list`; `testListReturnsAllBooksOrderedByID` |
| R3 | GET /books ?author= filter | ✓ implemented | `BookStore.list(author:)` `lower(author)=lower(?)`; `testListBooksFiltersByAuthorQueryParameter`, `testListFiltersByAuthorCaseInsensitively` |
| R4 | GET /books/{id} single book | ✓ implemented | `BookRouter.bookItem` GET → `BookStore.get`; 404 path `testGetMissingBookReturns404` |
| R5 | PUT /books/{id} updates | ✓ implemented | `BookStore.update` + 404 when absent; `testUpdateReplacesBookFields`, `testUpdateMissingBookReturns404` |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `BookStore.delete` → 204; `testDeleteBookReturns204AndRemovesIt` |
| R7 | Data stored in SQLite | ✓ implemented | `BookStore.swift` `import SQLite3`, `CREATE TABLE books`; Package.swift links `sqlite3` |
| R8 | JSON responses + status codes | ✓ implemented | `HTTPResponse.json`/`.error`; 201/200/204/400/404/405; `testValidationAndErrorResponsesOverHTTP` |
| R9 | title & author required (400) | ✓ implemented | `BookRouter.validatedInput`; `testCreateBookRejectsMissingTitle`/`...MissingAuthor`/`...BlankTitle` |
| R10 | GET /health | ✓ implemented | `BookRouter.health` → `{"status":"ok"}`; `testHealthReturnsOK`, `testHealthEndpointOverHTTP` |
| R11 | README with setup/run | ✓ implemented | `README.md` — Build/Run, env vars, endpoints, project layout |
| R12 | ≥3 unit/integration tests | ✓ implemented | 36 test functions across 4 files; `test_coverage=1.0` |

No prompt-factor requirements: the `neutral` prompt prescribes no methodology (only "include tests", already R12).

## Build & Test

Not re-run — stored scores used per skill policy:

```text
scores.json
test_coverage = 1.0   (build + all tests pass)
defect_rate   = 1.0
code_quality  = 0.833
maintainability = 0.884
idiomatic     = 0.85
```

Skip detection: `grep XCTSkip|disabled|XCTExpectFailure Tests/` → none. Effective tests = 36 passed + 0 failed = 36.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 861 |
| Lines of code (tests) | 520 |
| Files (source, excl. build artifacts) | 12 |
| Dependencies | 0 (Foundation + Network.framework + system libsqlite3 only) |
| Tests total | 36 |
| Tests effective | 36 |
| Skip ratio | 0% |
| Tokens (total incl. aux) | 3,005,697 (26 API calls) |

## Findings

All findings are info-level enhancements beyond the spec; no defects (full list in `findings.jsonl`):

1. [info] 405 Method Not Allowed with `Allow` header on known routes
2. [info] Case-insensitive author filter + `Location` header on 201 create
3. [info] Framing-aware HTTP parser with header/body size caps (7 dedicated tests)
4. [info] 36 tests, zero skipped — well above the ≥3 requirement

## Reproduce

```bash
cd "experiments/adrianco/experiment-101-metaharness-loop2/rest-api-crud/runs/agent=hermes-local_effort=default_language=swift_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json
grep -rcE 'func test' Tests
grep -rnE 'XCTSkip|disabled|XCTExpectFailure' Tests   # none
# build/test (optional, slow — stored test_coverage=1.0 already attests):
# swift test
```
