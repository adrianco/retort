# Evaluation: rest-api-crud · hermes-local / go / Muse-Glimmer-1.5-30B / q4cpp · rep 1

## Summary

- **Factors:** language=go, agent=hermes-local, model=llamacpp/Muse-Glimmer-1.5-30B, prompt=neutral, stack=q4cpp
- **Status:** ok — all 12 pinned requirements implemented; build + tests pass
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (REQUIREMENTS.json pinned list R1–R12)
- **Tests:** 5 test functions / 10 subtests, all pass / 0 failed / 0 skipped (10 effective)
- **Build:** pass — `defect_rate=1.0` (retort.db / scores.json); `go vet ./...` clean per agent log
- **Lint:** pass — `code_quality=0.9556` (scores.json)
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info)

Scores read from `scores.json` (not re-run): test_coverage=0.752, code_quality=0.9556, defect_rate=1.0, maintainability=0.9669, idiomatic=0.85, token_efficiency=0.0207.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `main.go:212` handler → `Store.Create` (`main.go:74`); `TestCreateAndGetBook` |
| R2 | GET /books lists all books | ✓ implemented | `main.go:225` → `Store.List` (`main.go:91`); `TestListAndAuthorFilter` |
| R3 | GET /books supports ?author= filter | ✓ implemented | `main.go:226` passes `?author`; `Store.List` LIKE filter `main.go:98-102`; `TestListAndAuthorFilter:144` |
| R4 | GET /books/{id} returns one book (404 if absent) | ✓ implemented | `main.go:234`, 404 at `main.go:241`; `TestCreateAndGetBook:97` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `main.go:251` → `Store.Update` (`main.go:129`); `TestUpdateAndDelete:168` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `main.go:272` → `Store.Delete` (`main.go:147`), 204; `TestUpdateAndDelete:187` |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `go-sqlite3` driver `main.go:15`; `NewStore` CREATE TABLE `main.go:56-63` |
| R8 | JSON responses + appropriate status codes | ✓ implemented | `writeJSON`/`writeError` `main.go:164-172`; 201/200/204/400/404/500 across handlers |
| R9 | Validation: title and author required | ✓ implemented | `decodeBody` `main.go:184-191`; `TestCreateValidation` (5 cases) |
| R10 | GET /health health check | ✓ implemented | `main.go:208-210` returns `{"status":"ok"}`; `TestHealth` |
| R11 | README.md with setup/run instructions | ✓ implemented | `README.md` — setup, run, env vars, endpoints, curl examples, tests |
| R12 | At least 3 unit/integration tests | ✓ implemented | `main_test.go` — 5 functions, 10 subtests; test_coverage=0.752 (>0) |

No prompt-factor requirements (`prompt=neutral`, not an extra instruction file).

## Build & Test

Scores read from `scores.json` / `retort.db` — build and tests were **not** re-run (per skill step 2).

```text
defect_rate = 1.0        ⇒ build + tests succeeded
test_coverage = 0.752    ⇒ tests executed, 75.2% statement coverage
code_quality = 0.9556    ⇒ lint/quality (Lint: pass)
```

Agent log (`_agent_stdout.log`) corroborates: "`go vet ./...` clean, `go test ./...` passes, and a live smoke test of the built binary confirmed correct status codes" for all endpoints.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source: main.go) | 308 |
| Lines of code (tests: main_test.go) | 197 |
| Files (source + config) | 5 (main.go, main_test.go, go.mod, go.sum, README.md) |
| Dependencies (direct) | 1 (`github.com/mattn/go-sqlite3`) |
| Tests total | 5 functions / 10 subtests |
| Tests effective | 10 (0 skipped) |
| Skip ratio | 0% |
| Statement coverage | 75.2% |

## Findings

All 3 findings are info-level behavioral notes (full list in `findings.jsonl`):

1. [info] PUT /books/{id} is a full replace; omitted year/isbn reset to zero-values (spec-compliant).
2. [info] ?author= filter is a case-insensitive substring match, not exact (documented in README).
3. [info] Token efficiency very low (0.021) for this local q4cpp stack — cost signal, not a defect.

No critical/high/medium/low findings: the run fully implements the spec, builds, and passes all tests with no skips.

## Reproduce

```bash
cd "experiments/adrianco/experiment-116-muse-glimmer-15/rest-api-crud/runs/agent=hermes-local_language=go_model=llamacpp/Muse-Glimmer-1.5-30B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                                    # stored mechanical scores (not re-run)
grep -nE "^func (Test|Benchmark)" main_test.go     # 5 test functions
grep -rcE 't\.Skip\(|t\.Skipf\(' . --include='*.go'  # 0 skips
# Optional verification (NOT required by this skill):
# go vet ./... && go test -cover ./...
```
