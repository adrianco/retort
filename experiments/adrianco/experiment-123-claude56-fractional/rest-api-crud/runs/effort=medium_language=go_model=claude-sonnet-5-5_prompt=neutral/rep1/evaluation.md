# Evaluation: effort=medium_language=go_model=claude-sonnet-5-5_prompt=neutral · rep 1

## Summary

- **Factors:** language=go, model=claude-sonnet-5-5, prompt=neutral, effort=medium
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list `../../../../REQUIREMENTS.json`)
- **Tests:** passed (all) / 0 failed / 0 skipped — 4 test functions effective
- **Build:** pass — from `defect_rate=1.0` / `test_coverage=0.746` in `scores.json` (not re-run)
- **Lint:** pass — `code_quality=0.9556` in `scores.json`
- **Architecture:** `run-summary` skill unavailable in this session; summary omitted (single-package `main.go` + `main_test.go`)
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 2 info)

Stored scores (from `scores.json`, authoritative — toolchain not re-run):
`test_coverage=0.746`, `defect_rate=1.0` (build + tests passed), `code_quality=0.9556`,
`maintainability=0.9251`, `idiomatic=0.75`, `token_efficiency=0.0645`.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `main.go:99` `create` → `INSERT INTO books`, 201 + Location |
| R2 | GET /books lists all | ✓ implemented | `main.go:114` `list` → `SELECT ... ORDER BY id`, 200 |
| R3 | GET /books ?author= filter | ✓ implemented | `main.go:117-120` `WHERE author = ? COLLATE NOCASE`; test `main_test.go:71` |
| R4 | GET /books/{id} single (404) | ✓ implemented | `main.go:139` `get`; `main.go:147` 404 on `ErrNoRows` |
| R5 | PUT /books/{id} updates | ✓ implemented | `main.go:157` `update`; 404 when 0 rows affected |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `main.go:179` `remove`; 204 success / 404 missing |
| R7 | SQLite / embedded DB | ✓ implemented | `main.go:13` `modernc.org/sqlite`; `main.go:32` CREATE TABLE; file `books.db` |
| R8 | JSON + correct HTTP codes | ✓ implemented | `writeJSON`/`writeErr` `main.go:58-66`; 201/200/204/400/404/500/503 |
| R9 | Validation: title+author required | ✓ implemented | `main.go:77-82` `decode` rejects blank title/author → 400; test `main_test.go:59` |
| R10 | GET /health | ✓ implemented | `main.go:43-49` pings DB, 200 ok / 503 unhealthy |
| R11 | README with setup/run | ✓ implemented | `README.md` — Run / Test / Endpoints sections |
| R12 | ≥3 unit/integration tests | ✓ implemented | 4 `func Test*` in `main_test.go`; `test_coverage=0.746 > 0` |

## Build & Test

Not re-run — stored scores used per skill policy (`scores.json`):

```text
defect_rate   = 1.0     # build + tests succeeded
test_coverage = 0.746   # tests executed, 74.6% coverage
code_quality  = 0.9556
```

Tests present (`go test ./...`): `TestHealth`, `TestCRUD`, `TestValidation`, `TestListFilter`.
Skip scan (`t.Skip`/`t.Skipf`): 0 — no disabled tests.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 297 (main.go 212, main_test.go 85) |
| Files (excl .git) | 12 |
| Dependencies (go.sum lines; all indirect, sqlite driver) | 20 |
| Tests total | 4 functions |
| Tests effective | 4 (0 skipped) |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

Top findings (full list in `findings.jsonl`) — no critical/high/medium:

1. [low] PUT is a full replace and requires title+author (`main.go:162`) — acceptable for R5.
2. [info] Request bodies capped at 1MiB beyond spec (`main.go:70`).
3. [info] `?author=` is exact case-insensitive match, not substring (`main.go:118`).

## Reproduce

```bash
cd "/Users/adriancockcroft/code/retort/experiments/adrianco/experiment-123-claude56-fractional/rest-api-crud/runs/effort=medium_language=go_model=claude-sonnet-5-5_prompt=neutral/rep1"
cat scores.json                                   # stored build/test/lint scores (authoritative)
cat ../../../../REQUIREMENTS.json                 # pinned 12-requirement checklist
grep -rE "t\.Skip\(|t\.Skipf\(" . --include="*.go" | wc -l   # skip scan → 0
grep -cE "^func Test" main_test.go                # test function count → 4
# optional full verification (not required; scores are authoritative):
# go test ./...
```
