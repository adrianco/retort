# Evaluation: swift · llamacpp/Qwen4-35B-A3B-mtp · neutral · q4mtp · rep 1

## Summary

- **Factors:** language=swift, model=llamacpp/Qwen4-35B-A3B-mtp, agent=hermes-local, prompt=neutral, stack=q4mtp (framework=unknown/none)
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 31 passed / 0 failed / 0 skipped (31 effective)
- **Build:** pass — from `test_coverage=1.0` (scores.json)
- **Lint:** pass — `code_quality=0.833` (scores.json); agent reports no build warnings
- **Architecture:** `run-summary` skill unavailable in this harness; see README.md "Project layout" / "Design notes" and the module breakdown below
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info — all enhancements)

## Requirements

Source: pinned `REQUIREMENTS.json` (constant 12-item denominator for this task).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `BookRoutes.swift:80-113` → `BookRepository.create` (`BookRepository.swift:57`); 201 + Location; tests `BookAPIServerTests.swift:65-86` |
| R2 | GET /books lists all books | ✓ implemented | `BookRoutes.swift:116-123`; `listUnchecked` ORDER BY id; tests `:133-150` |
| R3 | GET /books supports ?author= filter | ✓ implemented | `BookRoutes.swift:118` `request.queryItem("author")` → `BookRepository.swift:128-155` (case-insensitive substring, escaped LIKE); tests `:152-178` |
| R4 | GET /books/{id} returns one book (404 if absent) | ✓ implemented | `BookRoutes.swift:126-138`; tests `:182-203` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `BookRoutes.swift:142-196` (partial update, explicit-null clear); `BookRepository.swift:171-218`; tests `:207-251` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `BookRoutes.swift:199-211`; `deleteUnchecked` `:220-230`; tests `:255-268` |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `BookRepository.swift` uses `SQLite3`, `sqlite3_open_v2`, real table `books` with migration `:89-100` |
| R8 | JSON responses with appropriate status codes | ✓ implemented | JSON helpers `BookRoutes.swift:6-30`; 201/200/204/400/404/405/500 used throughout; `Content-Type: application/json` |
| R9 | Input validation: title and author required | ✓ implemented | `BookRoutes.swift:84-89` rejects missing/blank/non-string title & author (400); tests `:88-114` |
| R10 | GET /health endpoint | ✓ implemented | `BookRoutes.swift:75-77` returns `{"status":"ok"}`; test `:56-61` |
| R11 | README.md with setup and run instructions | ✓ implemented | `README.md` (5.8 KB): Build / Run / Tests / Endpoints / Example session sections |
| R12 | At least 3 unit/integration tests | ✓ implemented | 31 test functions (25 HTTP integration + 6 repository unit); `test_coverage=1.0` |

No requirements partial or missing. No "implemented by stub" cases — every route is backed by real SQLite operations exercised by tests.

## Build & Test

Build/test were **not re-run** — stored mechanical scores from `scores.json` (inline gate) are authoritative:

```text
scores.json
test_coverage   = 1.0    → build succeeded + all tests passed
defect_rate     = 1.0    → build+test success
code_quality    = 0.833
maintainability = 0.779
idiomatic       = 0.8
token_efficiency= 0.0119
```

Agent's own verification log (`_agent_stdout.log`): `swift build` clean with no warnings; `swift test` 31/31 pass; live curl smoke test of every endpoint; SQLite persistence and SIGTERM shutdown confirmed.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (Sources + Tests, .swift) | 1795 |
| Files (excl. build artifacts) | 23 |
| Dependencies | 0 external (Foundation + SQLite3 only) |
| Tests total | 31 |
| Tests effective | 31 |
| Skip ratio | 0% |
| Build/test | pass (test_coverage=1.0) |

## Module breakdown (architecture)

- `Sources/BookAPI/main.swift` — CLI entry (`--host/--port/--db`, `:memory:`), graceful SIGINT/SIGTERM.
- `Sources/BookAPIKit/HTTPServer.swift` — thread-per-connection POSIX socket server (timeouts, size limits, SO_NOSIGPIPE).
- `Sources/BookAPIKit/HTTPMessage.swift` — request/response types + HTTP/1.1 parser.
- `Sources/BookAPIKit/Router.swift` — `/books/:id` pattern matching, 405 + Allow header, trailing-slash equivalence.
- `Sources/BookAPIKit/BookRoutes.swift` — handlers, JSON encode/decode, validation.
- `Sources/BookAPIKit/BookRepository.swift` — thread-safe (serial queue) SQLite layer, prepared statements, parameterised queries.
- `Sources/BookAPIKit/Book.swift` — `Book` model (stable null-including JSON shape) + `BookUpdate` partial-update descriptor.

## Findings

All findings are info-level enhancements (no defects at or above `low`):

1. [info] Zero-dependency hand-rolled HTTP/1.1 server — deliberate, builds offline.
2. [info] `?author` filter is case-insensitive substring match beyond spec, with LIKE wildcards correctly escaped (no injection).
3. [info] 405 + Allow header and strict input typing (rejects boolean/non-integral year; PUT explicit-null clearing).

## Reproduce

```bash
cd "experiments/adrianco/experiment-103-qwen4-mtp/rest-api-crud/runs/agent=hermes-local_language=swift_model=llamacpp/Qwen4-35B-A3B-mtp_prompt=neutral_stack=q4mtp/rep1"
cat scores.json                                   # stored mechanical scores (authoritative)
grep -rhE "func test" Tests --include="*.swift" | wc -l   # 31
grep -rnE "XCTSkip|\.disabled" Tests              # 0 skips
# Full re-verify (optional, slow): swift build && swift test
```
