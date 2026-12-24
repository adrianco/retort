# Evaluation: effort=xhigh_language=go_model=claude-sonnet-5-5_prompt=neutral · rep 1

## Summary

- **Factors:** language=go, model=claude-sonnet-5-5, prompt=neutral, effort=xhigh (agent/framework unknown)
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 15 test functions, all passing / 0 failed / 0 skipped (15 effective) — `defect_rate=1.0`, `test_coverage=0.762`
- **Build:** pass (from `scores.json`: `defect_rate=1.0` ⇒ build+test succeeded — not re-run)
- **Lint:** pass — `code_quality=1.0` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 4 info)

Scores read from `{run_dir}/scores.json` (inline gate output); build/test/lint NOT re-run per skill policy.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `handlers.go:40,70 handleCreateBook` → `store.go:79 Create` (INSERT RETURNING), 201 + Location |
| R2 | GET /books lists all books | ✓ implemented | `handlers.go:41,84 handleListBooks` → `store.go:103 List`; empty list is `[]` not null |
| R3 | GET /books supports ?author= filter | ✓ implemented | `handlers.go:85` reads `author` query; `store.go:106-109` `WHERE author = ? COLLATE NOCASE`; test `TestListBooks` filter cases |
| R4 | GET /books/{id} returns single book (404 if absent) | ✓ implemented | `handlers.go:44,94 handleGetBook`; `store.go:94 ErrNotFound`→404 via `storeError`; `TestGetBookNotFound` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `handlers.go:45,107 handleUpdateBook` → `store.go:131 Update` (UPDATE RETURNING); `TestUpdateBook` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `handlers.go:46,124 handleDeleteBook` → `store.go:146 Delete`; 204; `TestDeleteBook` |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `store.go:11 modernc.org/sqlite` (pure-Go), schema `store.go:17`, persistence test `TestStorePersistsAcrossReopen` |
| R8 | JSON responses with appropriate status codes | ✓ implemented | `handlers.go:221 writeJSON` sets JSON content-type; 201/200/204/400/404/405/413/503 used throughout |
| R9 | Validation: title and author required | ✓ implemented | `book.go:49 Validate` rejects empty/blank title & author (400); `TestCreateValidation` covers missing/blank |
| R10 | GET /health health check | ✓ implemented | `handlers.go:37,59 handleHealth` pings DB → 200 ok / 503; `TestHealth` |
| R11 | README.md with setup & run instructions | ✓ implemented | `README.md` (7.2 KB): setup, `go run .`, env vars, endpoint docs, curl examples |
| R12 | At least 3 unit/integration tests | ✓ implemented | 15 test functions, `test_coverage=0.762 > 0`, 0 skipped |

## Build & Test

Not re-run — stored scores used per skill policy:

```text
scores.json
  defect_rate    = 1.0   (build + tests succeeded)
  test_coverage  = 0.762 (coverage ratio; tests executed and passed)
  code_quality   = 1.0   (lint/quality)
  idiomatic      = 0.92
  maintainability= 0.848
```

Skip scan (`grep -rE "t\.Skip\(|t\.Skipf\("`): 0 — no skipped/disabled tests.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 641 |
| Lines of code (tests) | 520 |
| Files (excl. build artifacts) | 17 (incl. logs, go.mod/sum) |
| Go source files | 4 + 2 test |
| Dependencies (go.sum lines) | 50 (modernc.org/sqlite transitive) |
| Tests total | 15 functions (many table-driven) |
| Tests effective | 15 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

Top findings (full list in `findings.jsonl`) — all informational, no defects:

1. [info] E1 — Strict request hardening beyond spec (1 MiB body cap, rejects trailing JSON docs, 413)
2. [info] E2 — Production server concerns beyond spec (server timeouts, graceful shutdown, panic recoverer)
3. [info] E3 — Test suite far exceeds the 3-test minimum (15 tests, 0 skipped)
4. [info] E4 — Coverage 76.2%, not full (some error branches untested; build+tests still pass)

## Reproduce

```bash
cd "experiments/adrianco/experiment-123-claude56-fractional/rest-api-crud/runs/effort=xhigh_language=go_model=claude-sonnet-5-5_prompt=neutral/rep1"
cat scores.json                                             # stored build/test/lint scores
grep -rnE "t\.Skip\(|t\.Skipf\(" . --include="*.go" | wc -l  # 0 skips
wc -l book.go main.go handlers.go store.go                   # source LOC
# (optional re-verify) go test ./...
```
