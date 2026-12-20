# Evaluation: agent=codex effort=low language=swift model=gpt-6.3-astra prompt=neutral · rep 1

## Summary

- **Factors:** language=swift, model=gpt-6.3-astra, agent=codex, effort=low, prompt=neutral
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list from `REQUIREMENTS.json`)
- **Tests:** 5 passed / 0 failed / 0 skipped (5 effective) — from `test_coverage=1.0`
- **Build:** pass — from `scores.json` (`test_coverage=1.0` ⇒ build + all tests passed; not re-run)
- **Lint:** pass — `code_quality=0.8333` from `scores.json`
- **Architecture:** `run-summary` skill unavailable in this session; see inline notes below.
- **Findings:** 2 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 2 info)

## Requirements

Checklist is the pinned `REQUIREMENTS.json` (constant 12-item denominator for all runs of this task). The neutral prompt factor adds no additional checkable instructions (it only asks for tests, covered by R12), so there are no `P*` items.

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates book (title, author, year, isbn) | ✓ implemented | `API.swift:98-113` decodes `Book` (all 4 fields, `API.swift:4-10`) and INSERTs; 201. Tested `BooksTests.swift:9` |
| R2 | GET /books lists all books | ✓ implemented | `API.swift:91-94` `SELECT id, document FROM books ORDER BY id`. Tested `BooksTests.swift:32` |
| R3 | GET /books supports ?author= filter | ✓ implemented | `API.swift:92-94` adds ` WHERE author = ?`. Tested `BooksTests.swift:33-34` |
| R4 | GET /books/{id} single (404 if absent) | ✓ implemented | `API.swift:95-97` returns one or `.error(404)`. Tested `BooksTests.swift:12,20` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `API.swift:105-108` UPDATE, 404 when `sqlite3_changes==0`. Tested `BooksTests.swift:17,21` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `API.swift:114-117` DELETE, 404 when no row. Tested `BooksTests.swift:19,22` |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `API.swift:1,29-48` SQLite3 file-backed table; file persists across instances. Tested `BooksTests.swift:46-51` |
| R8 | JSON responses with appropriate status codes | ✓ implemented | `API.swift:16-24` JSON encode; 201/200/400/404/405/413/500 used throughout; `main.swift:22` sets `Content-Type: application/json` |
| R9 | Validation: title and author required | ✓ implemented | `API.swift:100-102` trims and rejects empty → 400; missing field fails decode → 400 (`API.swift:99`). Tested `BooksTests.swift:38-41` |
| R10 | GET /health health-check | ✓ implemented | `API.swift:82-85` returns `{"status":"ok"}`. Tested `BooksTests.swift:42` |
| R11 | README with setup and run instructions | ✓ implemented | `README.md:1-45` — prerequisites, `swift build/test/run`, env var, curl examples |
| R12 | ≥3 unit/integration tests | ✓ implemented | 5 test methods in `BooksTests.swift`; `test_coverage=1.0` (all ran and passed) |

## Build & Test

Not re-run — stored mechanical scores from `scores.json` are authoritative (inline-gate run):

```text
scores.json
  test_coverage = 1.0    => swift build + swift test passed, all tests ran
  defect_rate   = 1.0    => build+test succeeded
  code_quality  = 0.8333 => lint/quality
  maintainability = 0.5937
  idiomatic     = 0.72
  token_efficiency = 0.0209
```

Skip detection: `grep -rnE "XCTSkip|skipIf|.skip"` over `*.swift` → none. All 5 tests are effective.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 184 (`main.swift` 56, `API.swift` 122, `Package.swift` 6) |
| Files (source) | 4 (`main.swift`, `API.swift`, `Package.swift`, `README.md`) + `BooksTests.swift` (61 LOC) |
| Dependencies | 0 external (system `SQLite3` + `Network`, no SwiftPM deps) |
| Tests total | 5 |
| Tests effective | 5 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run; scored inline) |

## Findings

Full list in `findings.jsonl`. No correctness, build, test, or requirement findings — the run is clean. The two recorded items are info-level enhancements (zero penalty weight):

1. [info] Author filter is case-sensitive exact match — satisfies R3; broader matching would be a usability improvement, not a spec requirement.
2. [info] HTTP server handles one request per connection (no keep-alive) — documented limitation, acceptable for the task.

## Reproduce

```bash
cd "experiments/adrianco/experiment-115-gpt63-astra/rest-api-crud/runs/agent=codex_effort=low_language=swift_model=gpt-6.3-astra_prompt=neutral/rep1"
cat scores.json          # stored mechanical scores (test_coverage=1.0 => build+test pass)
cat ../../../REQUIREMENTS.json   # pinned 12-item checklist
grep -rnE "XCTSkip|skipIf|\.skip" --include="*.swift" .   # skip detection (none)
grep -rcE "func test" --include="*Tests.swift" .          # 5 tests
# Optional full rebuild (not required; scores already stored):
#   swift build && swift test
```
