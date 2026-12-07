# Evaluation: swift · llamacpp/Qwen4-35B-A3B-mtp · neutral · q4mtp · rep 1

## Summary

- **Factors:** language=swift, model=llamacpp/Qwen4-35B-A3B-mtp, agent=hermes-local, prompt=neutral, stack=q4mtp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list from `REQUIREMENTS.json`)
- **Tests:** 17 passed / 0 failed / 0 skipped (17 effective) — from `test_coverage=1.0`
- **Build:** pass (from `scores.json` / retort scoring — not re-run)
- **Lint:** pass — `code_quality=0.833` (scores.json)
- **Architecture:** see `summary/index.md`
- **Findings:** 2 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 2 info)

Scores read from `{run_dir}/scores.json` (build/test not re-run, per skill): `test_coverage=1.0` (build + all tests pass), `code_quality=0.833`, `defect_rate=1.0`, `maintainability=0.615`, `idiomatic=0.75`, `token_efficiency=0.0119`.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `BookAPIApp.swift:45 createBook`; `BookStore.swift:76 create`; test `testCreateBookReturns201WithLocationHeader` |
| R2 | GET /books lists all | ✓ implemented | `BookAPIApp.swift:62 listBooks`; `BookStore.swift:109 list`; test `testListBooksAndAuthorFilter` |
| R3 | GET /books ?author= filter | ✓ implemented | `BookAPIApp.swift:64`; `BookStore.swift:115` case-insensitive `instr(lower(author),...)`; tests `testListFiltersByAuthorCaseInsensitively`, `testListBooksAndAuthorFilter` |
| R4 | GET /books/{id} (404 if absent) | ✓ implemented | `BookAPIApp.swift:74 getBook`; `BookStore.swift:135 get`; test `testGetBookById` (200 + 404 cases) |
| R5 | PUT /books/{id} updates | ✓ implemented | `BookAPIApp.swift:88 updateBook` (merge semantics); `BookStore.swift:148 update`; test `testUpdateBookMergesProvidedFields` |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `BookAPIApp.swift:137 deleteBook`; `BookStore.swift:182 delete`; test `testDeleteBook` |
| R7 | SQLite / embedded DB | ✓ implemented | `BookStore.swift:2 import SQLite3`, `:47 sqlite3_open_v2`, `:57 CREATE TABLE`; persistence test `testDatabasePersistsAcrossReopen` |
| R8 | JSON + correct status codes | ✓ implemented | `HTTPServer.swift:41 HTTPResponse.json`; codes 201/200/204/400/404/405 across `BookAPIApp.swift`; `Allow` header on 405 |
| R9 | Validation: title & author required | ✓ implemented | `BookAPIApp.swift:181 requiredString` (required, non-empty, string); test `testCreateBookValidatesRequiredFields` (missing/empty/null/non-JSON → 400) |
| R10 | GET /health | ✓ implemented | `BookAPIApp.swift:17` returns `{"status":"ok"}`; test `testHealthEndpoint` |
| R11 | README with setup/run | ✓ implemented | `README.md` — Requirements, Build, Run, API, examples, tests |
| R12 | ≥ 3 tests | ✓ implemented | 17 tests (8 unit + 9 integration); `test_coverage=1.0` |

## Build & Test

Not re-run (per skill §2 — stored scores authoritative). Evidence from `scores.json`:

```text
test_coverage = 1.0   → swift build + swift test: 17/17 passed
defect_rate   = 1.0   → build + test succeeded
code_quality  = 0.833 → lint/quality
```

Agent's own `_agent_stdout.log` corroborates: "swift test: 17/17 passed", release build clean, live curl smoke test across all endpoints correct.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 1045 (4 source files) |
| Lines of code (tests) | 388 (2 test files) |
| Files (Sources + Tests) | 6 |
| Dependencies | 0 (zero external packages; system SQLite3 only) |
| Tests total | 17 |
| Tests effective | 17 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

Top findings (full list in `findings.jsonl`):

1. [info] Defensive `XCTSkip` in `createdBookID` helper (`HTTPIntegrationTests.swift:90`) — conditional guard, never fires (all 17 tests ran).
2. [info] Production-grade server hardening beyond spec (size caps, SIGPIPE ignored, socket timeouts, IPv6 dual-stack, poll-based accept loop).

No correctness, build, or missing-requirement findings.

## Reproduce

```bash
cd "experiments/adrianco/experiment-103-qwen4-mtp/rest-api-crud-deepen/runs/agent=hermes-local_language=swift_model=llamacpp/Qwen4-35B-A3B-mtp_prompt=neutral_stack=q4mtp/rep1"
cat scores.json                                   # stored build/test/lint scores (authoritative)
cat ../../../../REQUIREMENTS.json                 # pinned 12-requirement checklist
grep -rE "func test" Tests --include="*.swift" | wc -l   # 17
grep -rnE "XCTSkip|\.skip\(" Tests --include="*.swift"   # one defensive XCTSkip helper
# Optional re-verify (slow, not required): swift build -c release && swift test
```
