# Evaluation: swift · Muse-Glimmer-1.5-30B-medium · neutral/q4med · rep 1

## Summary

- **Factors:** language=swift, agent=hermes-local, model=llamacpp/Muse-Glimmer-1.5-30B-medium, prompt=neutral, stack=q4med
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing
- **Tests:** 7 passed / 0 failed / 0 skipped (7 effective) — from `test_coverage=1.0`
- **Build:** pass (not re-run; `test_coverage=1.0` in scores.json ⇒ build + tests passed)
- **Lint:** pass — `code_quality=0.83` from scores.json
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 3 info)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `HTTPServer.swift:45-54` → `BookStore.create` |
| R2 | GET /books lists all | ✓ implemented | `HTTPServer.swift:44` → `BookStore.list` |
| R3 | GET /books ?author= filter | ✓ implemented | `HTTPServer.swift:44`; `BookStore.swift:52-66` escaped `LIKE` |
| R4 | GET /books/{id} single (404) | ✓ implemented | `HTTPServer.swift:66-68` returns 404 if absent |
| R5 | PUT /books/{id} update | ✓ implemented | `HTTPServer.swift:69-79`; `BookStore.update` (404 if no row) |
| R6 | DELETE /books/{id} | ✓ implemented | `HTTPServer.swift:80-81` → 204/404 |
| R7 | SQLite / embedded DB | ✓ implemented | `BookStore.swift:2,23` `import SQLite3`, real table; file-persistence test |
| R8 | JSON + HTTP status codes | ✓ implemented | `HTTPResponse.json`; 201/200/204/400/404/405/500 |
| R9 | Validation: title & author required | ✓ implemented | `Book.swift:30-39`; tested `BookAPITests.swift:56-61` |
| R10 | GET /health | ✓ implemented | `HTTPServer.swift:36-39` → `{"status":"ok"}` |
| R11 | README with setup/run | ✓ implemented | `README.md` (build/test/run, env vars) |
| R12 | ≥3 tests | ✓ implemented | 7 test functions, `test_coverage=1.0` |

## Build & Test

Not re-run — stored mechanical scores stand in (per skill step 2):

```text
scores.json: test_coverage=1.0  code_quality=0.8333  defect_rate=0.9584
             maintainability=0.6985  idiomatic=0.72  token_efficiency=0.0102
```

`test_coverage=1.0` ⇒ `swift build` + `swift test` succeeded with all tests passing. No skips detected (`grep XCTSkip|.skip Tests/` → 0).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (Swift source + tests) | 508 |
| Files (source + tests) | 5 |
| Dependencies | 0 (Foundation / Darwin / SQLite3 only) |
| Tests total | 7 |
| Tests effective | 7 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

Top findings (full list in `findings.jsonl`) — none at medium or above:

1. [low] POST/PUT accept any request body as JSON without checking Content-Type (`HTTPServer.swift:88-92`)
2. [info] Validation exceeds spec: year range + whitespace-only rejection (`Book.swift:30-42`)
3. [info] File-persistence test confirms SQLite durability across store re-open (`BookAPITests.swift:99-106`)
4. [info] GET /books returns full collection, no pagination (`HTTPServer.swift:44`)

## Reproduce

```bash
cd "experiments/adrianco/experiment-117-muse-rep2-effort/medium/runs/agent=hermes-local_language=swift_model=llamacpp/Muse-Glimmer-1.5-30B-medium_prompt=neutral_stack=q4med/rep1"
cat scores.json                 # stored mechanical scores (build/test not re-run)
grep -rE "XCTSkip|\.skip" Tests/ --include="*.swift" | wc -l   # skip count = 0
grep -cE "func test" Tests/BookAPITests/BookAPITests.swift      # 7
```
