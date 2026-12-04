# Evaluation: agent=claude-code effort=low language=swift model=claude-haiku-5-5 prompt=neutral stack=none · rep 1

## Summary

- **Factors:** language=swift, model=claude-haiku-5-5, agent=claude-code, effort=low, prompt=neutral, stack=none
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 7 passed / 0 failed / 0 skipped (7 effective) — `test_coverage=1.0` from `scores.json`
- **Build:** pass (implied by `test_coverage=1.0`; `swift build` runs before `swift test`)
- **Lint:** n/a — `code_quality=0.8333` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 4 info enhancements)

## Requirements

Pinned checklist from `rest-api-crud/REQUIREMENTS.json` (constant denominator = 12).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `Routes.swift:25` → `BookStore.create` `BookStore.swift:54` |
| R2 | GET /books lists all books | ✓ implemented | `Routes.swift:42` → `BookStore.list` `BookStore.swift:64` |
| R3 | GET /books ?author= filter | ✓ implemented | `Routes.swift:43` reads query param; `BookStore.swift:67` `WHERE author = ? COLLATE NOCASE`; `testListFiltersByAuthor` |
| R4 | GET /books/{id} single book (404 if absent) | ✓ implemented | `Routes.swift:48-56` returns 404 when `find` is nil |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `Routes.swift:58-78` → `BookStore.update` `BookStore.swift:87` (404 on missing id) |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `Routes.swift:80-88` → `BookStore.delete` `BookStore.swift:98` (204/404) |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `BookStore.swift:2` `import SQLite3`; real `sqlite3_*` prepared statements, file-backed in `main.swift:6` |
| R8 | JSON responses with appropriate status codes | ✓ implemented | `jsonResponse` `Routes.swift:104`; 201/200/204/400/404/503 across routes |
| R9 | Input validation: title & author required | ✓ implemented | `BookValidator.validate` `Book.swift:52`; `testCreateRejectsMissingTitleAndAuthor` |
| R10 | GET /health health check | ✓ implemented | `Routes.swift:19` → `BookStore.ping` `BookStore.swift:50`; `testHealthEndpointReturnsOK` |
| R11 | README with setup and run instructions | ✓ implemented | `README.md` — build/test/run, env vars, endpoint table |
| R12 | At least 3 unit/integration tests | ✓ implemented | 7 test funcs in `BookAPITests.swift`; `test_coverage=1.0` |

No requirements partial or missing. No requirement scored on a stub.

## Build & Test

Not re-run — stored mechanical scores used per the evaluate-run skill.

```text
source: scores.json
test_coverage = 1.0   → swift build + swift test passed, all tests executed
defect_rate   = 1.0   → build+test succeeded
code_quality  = 0.8333
maintainability = 0.8143
idiomatic     = 0.55
token_efficiency = 0.0293
```

7 test functions, 0 skips/XCTSkip/disabled (grep over `Tests/`).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (Swift source + tests) | 522 |
| Files (excl. build artifacts) | 17 |
| Dependencies (direct) | 1 (hummingbird) |
| Tests total | 7 |
| Tests effective | 7 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

No deductive findings. 4 info-level enhancements beyond spec (full list in `findings.jsonl`):

1. [info] ISBN-10/13 shape validation (`Book.swift:80`)
2. [info] Year-range validation `0...9999` (`Book.swift:61`)
3. [info] 64 KiB body cap + malformed-JSON → 400 (`Routes.swift:14,29`)
4. [info] Case-insensitive author filter (`BookStore.swift:67`)

## Reproduce

```bash
cd "experiments/adrianco/experiment-99-metaharness-router/rest-api-crud/runs/agent=claude-code_effort=low_language=swift_model=claude-haiku-5-5_prompt=neutral_stack=none/rep1"
cat scores.json                                   # stored mechanical scores (no re-run)
cat ../../REQUIREMENTS.json                        # pinned 12-requirement checklist
grep -cE "func test" Tests/BookAPITests/BookAPITests.swift   # 7
grep -rEc "XCTSkip|\.disabled" Tests/              # 0
# Optional live verification:
swift build && swift test
```
