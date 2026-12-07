# Evaluation: rest-api-crud · swift · Qwen4-35B-A3B-mtp (q4mtp) · rep 1

## Summary

- **Factors:** language=swift, agent=hermes-local, model=llamacpp/Qwen4-35B-A3B-mtp, prompt=neutral, stack=q4mtp, effort=default
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 36 passed / 0 failed / 0 skipped (36 effective) — from `test_coverage=1.0`
- **Build:** pass — not re-run (scores from `scores.json`)
- **Lint:** pass — `code_quality=0.8333` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 0 items in `findings.jsonl`

## Requirements

Checklist from the pinned `rest-api-crud/REQUIREMENTS.json` (constant denominator = 12).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `BookRoutes.swift:31,56 handleCreateBook` → `BookRepository.swift:105 createUnchecked` INSERT; test `testCreateBookReturns201WithLocation` |
| R2 | GET /books lists all books | ✓ implemented | `BookRoutes.swift:77 handleListBooks` → `BookRepository.swift:131 listUnchecked`; test `testListBooksReturnsAllBooks` |
| R3 | GET /books supports `?author=` filter | ✓ implemented | `BookRoutes.swift:79 request.queryItem("author")`; SQL `WHERE author LIKE` at `BookRepository.swift:137`; tests `testListBooksFiltersByAuthor`, `testAuthorFilterIsCaseInsensitiveSubstringMatch` |
| R4 | GET /books/{id} returns one book (404 if absent) | ✓ implemented | `BookRoutes.swift:86 handleGetBook` returns 404 via `notFound`; tests `testGetBookById`, `testGetMissingBookReturns404` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `BookRoutes.swift:100 handleUpdateBook` → `BookRepository.swift:174 updateUnchecked`; tests `testUpdateBookPartially`, `testUpdateMissingBookReturns404` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `BookRoutes.swift:117 handleDeleteBook` → `BookRepository.swift:218 deleteUnchecked`, returns 204; test `testDeleteBookReturns204AndRemovesIt` |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `BookRepository.swift:2 import SQLite3`, `sqlite3_open_v2`, `CREATE TABLE books` migration at :92 |
| R8 | JSON responses with appropriate HTTP status codes | ✓ implemented | `HTTPMessage.swift:91 makeJSONResponse` (Content-Type: application/json); 201/200/204/400/404/405/500 used across handlers |
| R9 | Input validation: title and author required | ✓ implemented | `BookRoutes.swift:172 parseNewBook` → `requiredString` rejects missing/empty/null with 400; test `testCreateBookValidationErrors` |
| R10 | GET /health health-check | ✓ implemented | `BookRoutes.swift:27` returns `{"status":"ok"}`; test `testHealthEndpoint` |
| R11 | README.md with setup & run instructions | ✓ implemented | `README.md` — Build/Run/Test sections with `swift build`/`swift run`/`swift test` |
| R12 | At least 3 unit/integration tests | ✓ implemented | 36 test functions across 3 files; `test_coverage=1.0` |

**Enhancements beyond spec (not deductions):** zero external dependencies (hand-rolled HTTP/1.1 server on POSIX sockets, system SQLite3); LIKE-wildcard escaping to match author input literally (`BookRepository.swift:303`); `UpdateField` enum distinguishes absent vs explicit-`null` PUT fields; explicit rejection of JSON booleans as `year`; `405` with `Allow` header; graceful SIGINT/SIGTERM shutdown; configurable `--host/--port/--db`.

## Build & Test

Build/test/lint were **not re-run** — mechanical scores were read from the archived `scores.json` (inline gate output from `retort run`):

```text
scores.json: test_coverage=1.0  defect_rate=1.0  code_quality=0.8333
             maintainability=0.8310  idiomatic=0.8  token_efficiency=0.0207
```

- `test_coverage=1.0` ⇒ build succeeded and all tests passed.
- `defect_rate=1.0` ⇒ build+test succeeded.
- `code_quality=0.8333` ⇒ lint pass signal.

Skipped/disabled tests: 0 (`grep -rniE "XCTSkip|XCTExpectFailure" Tests/` → none).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 1331 |
| Lines of code (tests) | 731 |
| Source files (.swift) | 11 |
| Dependencies (external) | 0 |
| Tests total | 36 |
| Tests effective | 36 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

None. All 12 pinned requirements are implemented with direct test coverage, the build and full test suite pass (`test_coverage=1.0`), and no tests are skipped or disabled. `findings.jsonl` is empty.

## Reproduce

```bash
cd "experiments/adrianco/experiment-104-metaharness-mtp/rest-api-crud/runs/agent=hermes-local_effort=default_language=swift_model=llamacpp/Qwen4-35B-A3B-mtp_prompt=neutral_stack=q4mtp/rep1"
cat scores.json                                    # mechanical scores (do not re-run build/test)
cat ../../../REQUIREMENTS.json                      # pinned 12-item checklist
grep -rE "func test" Tests/ --include="*.swift" | wc -l   # 36
grep -rniE "XCTSkip|XCTExpectFailure" Tests/ --include="*.swift" | wc -l  # 0
# full build/test (optional, slow): swift build && swift test
```
