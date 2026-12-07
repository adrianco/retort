# Evaluation: go · hermes-local · Qwen3-Coder-Next-4bit · stack m80 · rep 1

## Summary

- **Factors:** language=go, agent=hermes-local, model=mlxlocal/mlx-community--Qwen3-Coder-Next-4bit, prompt=neutral, effort=default, stack=m80
- **Status:** ok — full spec implemented; build + tests passed
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 3 top-level test funcs ran & passed / 0 failed / 0 skipped (3 effective); coverage 32.7%
- **Build:** pass (defect_rate=1.0 from scores.json)
- **Lint:** pass (code_quality=1.0 from scores.json)
- **Architecture:** `run-summary` skill unavailable in this environment — layout summarized inline below
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 1 medium, 3 low)

Scores read from `scores.json` (inline gate output), not re-run:
`test_coverage=0.327`, `defect_rate=1.0`, `code_quality=1.0`, `maintainability=0.847`, `idiomatic=0.7`, `token_efficiency=0.0129`.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `internal/handlers/handlers.go` createBookHandler → `storage.go` CreateBook (INSERT), returns 201 |
| R2 | GET /books lists all books | ✓ implemented | listBooksHandler → `storage.go` GetAllBooks |
| R3 | GET /books ?author= filter | ✓ implemented | listBooksHandler reads `?author=` → GetBooksByAuthor (LIKE LOWER match) |
| R4 | GET /books/{id} by id (404 if absent) | ✓ implemented | getBookHandler → GetBook; sql.ErrNoRows → 404 (see low finding re: error masking) |
| R5 | PUT /books/{id} updates | ✓ implemented | updateBookHandler → UpdateBook (UPDATE) |
| R6 | DELETE /books/{id} deletes | ✓ implemented | deleteBookHandler → DeleteBook (DELETE), 204 |
| R7 | SQLite / embedded DB storage | ✓ implemented | `internal/storage/storage.go` SQLiteStore, `github.com/mattn/go-sqlite3` in go.mod |
| R8 | JSON responses + proper status codes | ✓ implemented | handlers set Content-Type JSON + 201/200/404/400/204/500; not exercised by tests (medium finding) |
| R9 | Validate title & author required | ✓ implemented | `models/book.go` BookInput.Validate(); handlers return 400; model-level tested in `main_test.go:ValidationErrors` |
| R10 | GET /health | ✓ implemented | healthHandler returns 200 `{"status":"ok"}` |
| R11 | README with setup/run instructions | ✓ implemented | `README.md` — build/run/env/curl examples (note: claims "Chi router", code uses stdlib — low finding) |
| R12 | ≥3 unit/integration tests | ✓ implemented | 3 test funcs run; test_coverage=0.327 (>0) |

Requirement coverage: 12/12 = 1.0.

## Build & Test

Not re-run — scores read from `scores.json` per the evaluate-run skill (DB/inline gate already executed the Go toolchain):

```text
scores.json
  test_coverage = 0.327   (tests executed and passed; coverage 32.7%)
  defect_rate   = 1.0     (build + test succeeded)
  code_quality  = 1.0
```

Skip scan (`grep t.Skip`): 0 skipped tests.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 506 |
| Lines of code (tests) | 219 |
| Files (source, excl. harness logs) | 11 |
| Dependencies (go.sum lines) | 2 (go-sqlite3 + transitive) |
| Tests total | 3 top-level funcs (TestHealthCheck, TestBookAPI w/ 7 subtests, TestSQLiteStoreIntegration) |
| Tests effective | 3 (0 skipped) |
| Skip ratio | 0% |
| Coverage | 32.7% |

## Architecture (inline — run-summary unavailable)

Clean layered Go layout:
- `cmd/bookapi/main.go` — entry point; reads `DB_PATH`, builds SQLite store + router, serves `:8080`.
- `internal/models/book.go` — `Book`/`BookInput` types, `Validate()`, response DTOs, row scanners.
- `internal/storage/storage.go` — `Store` interface + `SQLiteStore` (schema init, CRUD, author filter).
- `internal/handlers/handlers.go` — stdlib `http.ServeMux` with Go 1.22 method+path routes; per-route handlers.

Dependency direction handlers → storage → models; storage is behind an interface (testable, though tests call it directly).

## Findings

Top findings (full list in `findings.jsonl`):

1. [medium] HTTP handler layer untested; `TestHealthCheck` asserts nothing — coverage 32.7%. Tests drive the storage layer directly, so routing/status-code/validation-response logic in `internal/handlers` is never exercised over HTTP.
2. [low] README claims a "Chi router" but the code uses the `net/http` stdlib `ServeMux` (no chi dependency in go.mod).
3. [low] PUT/DELETE on a non-existent id return 200/204 instead of 404 (RowsAffected ignored).
4. [low] `getBookHandler` maps every store error to 404, masking real DB errors as "not found".

No critical or high findings: the run implements the full spec, builds, and all tests pass.

## Reproduce

```bash
cd "experiments/adrianco/experiment-104-metaharness-mtp/rest-api-crud/runs/agent=hermes-local_effort=default_language=go_model=mlxlocal/mlx-community--Qwen3-Coder-Next-4bit_prompt=neutral_stack=m80/rep1"
cat scores.json                                  # stored mechanical scores (not re-run)
cat ../../../../REQUIREMENTS.json                 # pinned 12-requirement checklist
grep -rnE "^func Test" --include="*.go" .         # test functions
grep -rE "t\.Skip\(|t\.Skipf\(" --include="*.go" .  # skip scan (0)
find . -name "*.go" ! -name "*_test.go" | xargs wc -l  # source LOC
```
