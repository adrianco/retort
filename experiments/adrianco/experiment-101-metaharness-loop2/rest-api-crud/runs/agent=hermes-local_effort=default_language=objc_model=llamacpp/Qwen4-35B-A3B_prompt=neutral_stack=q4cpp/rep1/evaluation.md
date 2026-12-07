# Evaluation: objc · llamacpp/Qwen4-35B-A3B · q4cpp · neutral · rep 1

## Summary

- **Factors:** language=objc, model=llamacpp/Qwen4-35B-A3B, agent=hermes-local, stack=q4cpp, prompt=neutral, effort=default
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing
- **Tests:** 79 checks passed / 0 failed / 0 skipped (79 effective, across 3 suites)
- **Build:** pass (test_coverage=1.0 ⇒ build+tests ran from scores.json)
- **Lint:** pass — 0 warnings (code_quality=1.0 from scores.json; agent reports "no warnings" with `-Wall -Wextra`)
- **Architecture:** see `summary/index.md`
- **Findings:** 0 items in `findings.jsonl`

Scores read from `scores.json` (inline gate): `test_coverage=1.0`, `code_quality=1.0`,
`defect_rate=1.0`, `maintainability=0.722`, `idiomatic=0.78`. Build/tests were **not**
re-run per the skill; these stored scores stand in.

## Requirements

Checklist is the pinned `rest-api-crud/REQUIREMENTS.json` (12 items, constant denominator).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `BookAPI.m:91 handleCreate` → `BookStore.m:95 createBook` INSERT; returns 201 |
| R2 | GET /books lists all books | ✓ implemented | `BookAPI.m:116 handleList` → `BookStore.m:145 listBooksFilteredByAuthor:nil`; 200 `{books,count}` |
| R3 | GET /books supports `?author=` filter | ✓ implemented | `BookAPI.m:117` reads `request.query[@"author"]`; `BookStore.m:149` `WHERE author COLLATE NOCASE = ?` |
| R4 | GET /books/{id} returns one book (404 if absent) | ✓ implemented | `BookAPI.m:127 handleGet`; 404 at `:131`; malformed id → 400 at `:50` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `BookAPI.m:138 handleUpdate` → `BookStore.m:165 updateBook` (existence check → 404) |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `BookAPI.m:170 handleDelete` → `BookStore.m:212 deleteBookWithId`; 404 if no rows changed |
| R7 | Data stored in SQLite | ✓ implemented | `BookStore.m:3 #include <sqlite3.h>`, schema `:7`, prepared statements throughout; `-lsqlite3` in Makefile |
| R8 | JSON responses with appropriate HTTP status codes | ✓ implemented | `NSJSONSerialization` via `JSONData:` (`BookAPI.m:71`); codes 200/201/400/404/405/500 across handlers |
| R9 | Input validation: title and author required | ✓ implemented | `Book.m:28-38` reject empty/whitespace title or author → 400; tested `BookTests.m:110-124` |
| R10 | GET /health endpoint | ✓ implemented | `BookAPI.m:82 handleHealth` → 200 `{status:"ok"}` |
| R11 | README.md with setup and run instructions | ✓ implemented | `README.md` — Requirements/Build/Run/flags/curl examples present |
| R12 | At least 3 unit/integration tests | ✓ implemented | `Tests/BookTests.m` 3 suites, 79 CHECKs; `test_coverage=1.0` |

No enhancements-beyond-spec noted as deductions; the hand-rolled HTTP server and a
405/malformed-id handling path exceed the minimum but are within the task intent.

## Build & Test

Not re-run (per skill step 2 — stored scores authoritative). Toolchain and commands:

```text
make            # clang -fobjc-arc -Wall -Wextra ... -framework Foundation -lsqlite3 -> ./bookapi
```

```text
make test       # builds+runs ./bookapi-tests
# agent-reported result: 79 checks, 0 failures, ALL TESTS PASSED
# stored: test_coverage=1.0 (build+all tests passed), defect_rate=1.0
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source + tests) | 1470 |
| Source modules (.m) | 5 + 4 headers |
| Files (source, excl. build artifacts) | 10 |
| Dependencies (third-party) | 0 (Foundation + libsqlite3, system only) |
| Tests total | 79 checks (3 suites) |
| Tests effective | 79 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

None. All 12 requirements implemented, build+tests pass, no skipped/disabled tests,
no lint warnings. `findings.jsonl` is empty.

## Reproduce

```bash
cd "experiments/adrianco/experiment-101-metaharness-loop2/rest-api-crud/runs/agent=hermes-local_effort=default_language=objc_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                       # stored mechanical scores (authoritative)
cat ../../../../REQUIREMENTS.json      # pinned 12-item checklist
# optional re-verification (NOT required — stored scores stand in):
make && make test
```
