# Evaluation: effort=high language=go model=claude-sonnet-5-6 prompt=neutral · rep 1

## Summary

- **Factors:** language=go, model=claude-sonnet-5-6, effort=high, prompt=neutral
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 5 test functions (TestValidation runs 10 table subtests) passed / 0 failed / 0 skipped (all effective)
- **Build:** pass — `defect_rate=1.0` (scores.json); not re-run
- **Lint:** pass — `code_quality=1.0` (scores.json)
- **Coverage:** `test_coverage=0.783` (78.3%, scores.json)
- **Architecture:** see `summary/index.md`
- **Findings:** 5 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 5 info)

Scores read from `scores.json` (inline gate; this run is not yet in `retort.db`). Build/test/lint were NOT re-run per the skill.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `handlers.go:51 createBook` → `store.go:60 Create` INSERT |
| R2 | GET /books lists all books | ✓ implemented | `handlers.go:65 listBooks` → `store.go:75 List` |
| R3 | GET /books ?author= filter | ✓ implemented | `handlers.go:66` reads author; `store.go:78` WHERE author COLLATE NOCASE; `handlers_test.go:88` filter cases |
| R4 | GET /books/{id} single + 404 | ✓ implemented | `handlers.go:74 getBook`; `store.go:107` ErrNotFound → 404 (`handlers.go:194`) |
| R5 | PUT /books/{id} updates | ✓ implemented | `handlers.go:87 updateBook` → `store.go:114 Update` |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `handlers.go:104 deleteBook` → `store.go:122 Delete`; 204 |
| R7 | Data stored in SQLite | ✓ implemented | `store.go:9` modernc.org/sqlite; `store.go:39` CREATE TABLE books |
| R8 | JSON responses + correct status codes | ✓ implemented | `handlers.go:180 writeJSON`; 201/200/204/400/404/405/413/500/503 |
| R9 | Validation: title and author required | ✓ implemented | `handlers.go:158-171` problems map → 400; `handlers_test.go:107 TestValidation` |
| R10 | GET /health health check | ✓ implemented | `handlers.go:42 health` pings DB; `handlers_test.go:156 TestHealth` |
| R11 | README with setup/run instructions | ✓ implemented | `README.md` setup, run, endpoints, examples |
| R12 | >= 3 unit/integration tests | ✓ implemented | 5 `Test*` funcs in `handlers_test.go`; test_coverage=0.783 |

No prompt-factor requirements: `prompts/neutral.md` prescribes no checkable methodology.

## Build & Test

Not re-run (skill §2). Stored scores from `scores.json`:

```text
code_quality      = 1.0
test_coverage     = 0.783   (78.3% coverage; tests ran)
defect_rate       = 1.0     (build + tests passed)
maintainability   = 0.827
idiomatic         = 0.9
token_efficiency  = 0.089
```

Skip scan: `grep -rE "t\.Skip\(|t\.Skipf\(" --include=*.go` → 0 skips.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source + test, .go) | 582 |
| Source files (.go/.md/go.mod) | 7 |
| Direct dependencies | 1 (modernc.org/sqlite; 9 total incl. indirect) |
| Tests total (top-level funcs) | 5 |
| Tests effective | 5 (0 skipped) |
| Skip ratio | 0% |
| Build duration | not re-run |

## Findings

All 5 findings are `info` (enhancements beyond spec); none are deductions:

1. [info] Graceful shutdown on SIGINT/SIGTERM — `main.go:42`
2. [info] Strict JSON decoding, 1 MiB body cap, trailing-data rejection — `handlers.go:130`
3. [info] 405 + Allow header, JSON 404 fallback — `handlers.go:32`
4. [info] SQL-injection and case-insensitive author tests — `handlers_test.go:97`
5. [info] Health check pings the DB (503 when down) — `handlers.go:43`

## Reproduce

```bash
cd experiments/adrianco/experiment-123-claude56-fractional/rest-api-crud/runs/effort=high_language=go_model=claude-sonnet-5-6_prompt=neutral/rep1
cat scores.json
grep -rEn "t\.Skip\(|t\.Skipf\(" . --include="*.go" | wc -l
grep -rEn "^func Test" . --include="*_test.go"
# build/test NOT re-run — scores.json is authoritative
```
