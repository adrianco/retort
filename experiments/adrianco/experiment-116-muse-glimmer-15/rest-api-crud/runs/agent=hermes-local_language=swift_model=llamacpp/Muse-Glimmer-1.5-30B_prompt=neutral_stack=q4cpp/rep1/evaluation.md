# Evaluation: swift · hermes-local · Muse-Glimmer-1.5-30B · q4cpp · prompt=neutral · rep 1

## Summary

- **Factors:** language=swift, agent=hermes-local, model=llamacpp/Muse-Glimmer-1.5-30B, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 7 passed / 0 failed / 0 skipped (7 effective) — from `test_coverage=1.0`
- **Build:** pass (via `test_coverage=1.0`, `defect_rate=1.0` in `scores.json`)
- **Lint:** n/a — `code_quality=0.8333` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info)

Stored scores (`scores.json`, computed inline during `retort run`): `test_coverage=1.0`,
`defect_rate=1.0`, `code_quality=0.8333`, `maintainability=0.7269`, `idiomatic=0.78`,
`token_efficiency=0.0054`. Build/test were **not** re-run — scores are authoritative per the
evaluate-run contract.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `Router.swift:60 create()` → `BookStore.swift:96 create()` |
| R2 | GET /books lists all | ✓ implemented | `Router.swift:48 list()` → `BookStore.swift:108 all()` |
| R3 | GET /books ?author= filter | ✓ implemented | `BookStore.swift:111-120` LIKE match; `BookAPITests.swift:52` asserts filter |
| R4 | GET /books/{id}, 404 if absent | ✓ implemented | `Router.swift:53 get()`; 404 at `:55`; `BookAPITests.swift:83` |
| R5 | PUT /books/{id} updates | ✓ implemented | `Router.swift:71 update()`; `BookStore.swift:143`; 404 for unknown id (`:78`) |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `Router.swift:83 delete()` → 204; `BookStore.swift:157`; `BookAPITests.swift:75` |
| R7 | SQLite / embedded DB | ✓ implemented | `BookStore.swift:2 import SQLite3`, file-backed `CREATE TABLE`; `testStorePersistsAcrossInstances:87` |
| R8 | JSON + correct status codes | ✓ implemented | `Router.swift:15 json()`; 201/200/204/400/404/405/500 mapped; `HTTPServer.swift:110` reasons |
| R9 | Validation: title & author required | ✓ implemented | `Book.swift:44 BookValidation.error`; `BookAPITests.swift:57` (missing + whitespace + bad JSON → 400) |
| R10 | GET /health | ✓ implemented | `Router.swift:24` → `{"status":"ok"}`; `BookAPITests.swift:82` |
| R11 | README with setup/run | ✓ implemented | `README.md` — run, test, env vars, API table, curl examples |
| R12 | ≥ 3 tests | ✓ implemented | 7 test funcs in `Tests/BookAPITests/BookAPITests.swift`; `test_coverage=1.0` |

## Build & Test

Not re-run (per contract). Authoritative stored scores:

```text
scores.json: test_coverage=1.0  defect_rate=1.0   (⇒ build + all tests pass)
             code_quality=0.8333  maintainability=0.7269  idiomatic=0.78
```

Test inventory (`grep -c "func test"` = 7, 0 skips): CRUD round-trip, list+author filter,
validation (3 bad-input cases), update+delete+404, health+not-found, SQLite persistence across
reopen, and a live end-to-end HTTP test on an ephemeral port.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 475 |
| Test lines | 124 |
| Files (.swift) | 6 |
| Dependencies | 0 (POSIX sockets + system SQLite3 only) |
| Tests total | 7 |
| Tests effective | 7 |
| Skip ratio | 0% |
| Build | pass (stored) |

## Findings

All 3 findings are info-level (no deductions):

1. [info] R3 — `?author=` is a case-insensitive substring LIKE match, broader than exact (documented in README)
2. [info] R5 — PUT is a full replace requiring title+author (valid REST; no PATCH, not required)
3. [info] R8 — returns 405 for unmapped methods on known paths (good practice beyond spec)

## Reproduce

```bash
cd "experiments/adrianco/experiment-116-muse-glimmer-15/rest-api-crud/runs/agent=hermes-local_language=swift_model=llamacpp/Muse-Glimmer-1.5-30B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                              # authoritative build/test/quality scores
grep -rc "func test" Tests/                  # test count (7)
grep -rnE "XCTSkip|\.disabled" Tests/        # skip check (none)
# optional full re-run (not required): swift test
```
