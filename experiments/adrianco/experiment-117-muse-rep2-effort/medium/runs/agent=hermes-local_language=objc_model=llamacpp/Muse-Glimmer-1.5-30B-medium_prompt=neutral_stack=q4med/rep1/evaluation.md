# Evaluation: objc · hermes-local · Muse-Glimmer-1.5-30B-medium · q4med · rep 1

## Summary

- **Factors:** language=objc, agent=hermes-local, model=llamacpp/Muse-Glimmer-1.5-30B-medium, prompt=neutral, stack=q4med
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`, R1–R12)
- **Tests:** 30 passed / 0 failed / 0 skipped (30 effective) — 20 unit + 10 integration, per `_agent_stdout.log` ("20/20 unit … 10/10 live HTTP")
- **Build:** pass (test_coverage=1.0 from scores.json ⇒ build + all tests ran and passed)
- **Lint:** pass — code_quality=1.0 from scores.json
- **Architecture:** see `summary/index.md`
- **Findings:** 1 item in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 0 info)

Scores read from `scores.json` (inline gate during `retort run`): `test_coverage=1.0`, `code_quality=1.0`, `defect_rate=1.0`, `maintainability=0.659`, `idiomatic=0.2`, `token_efficiency=0.0137`. Build/test/lint NOT re-run per skill guidance.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `BookAPI.m:98-117`, `BookStore.m:createBookWithTitle…:60`; test `Tests/BookAPITests.m:28-33` |
| R2 | GET /books lists all books | ✓ implemented | `BookAPI.m:82-96`, `BookStore.m:allBooksWithAuthorFilter:116`; test `:49-50` |
| R3 | GET /books ?author= filter | ✓ implemented | `BookAPI.m:84-95` query parse; `BookStore.m:106-114` SQL `LIKE … ESCAPE`; test `:51-55` |
| R4 | GET /books/{id} single book (404 if absent) | ✓ implemented | `BookAPI.m:132-135`, `BookStore.m:bookWithID:89`; test `:58-62` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `BookAPI.m:137-173`, `BookStore.m:updateBookWithID:125`; test `:65-71` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `BookAPI.m:174-176`, `BookStore.m:deleteBookWithID:149`; test `:78-83` |
| R7 | Data in SQLite / embedded DB | ✓ implemented | `BookStore.m:2,14,19-26` opens sqlite3, CREATE TABLE books; prepared-stmt CRUD |
| R8 | JSON responses with appropriate status codes | ✓ implemented | `BookAPI.m:18-24` response/error helpers (201/200/204/400/404/405/500); `main.m:85-91` JSON framing |
| R9 | Validation: title and author required | ✓ implemented | `BookAPI.m:101-104` `isNonEmptyString` → 400; tests `:36-39` |
| R10 | GET /health health check | ✓ implemented | `BookAPI.m:77-80` returns 200 `{status:ok}`; test `:23-25` |
| R11 | README.md with setup and run instructions | ✓ implemented | `README.md:1-78` prerequisites, build/run, API table, examples, tests |
| R12 | ≥3 unit/integration tests | ✓ implemented | `Tests/BookAPITests.m` (20 assertions) + `Tests/run_integration.sh` (10 checks); test_coverage=1.0 |

No prompt-factor requirements: `prompt=neutral` maps to the neutral baseline (no extra checkable instructions beyond TASK.md).

Enhancements beyond spec (not deductions): integer-`year` validation rejects booleans/floats/strings (`BookAPI.m:30-39`); PUT supports partial update with explicit-null clearing of year/isbn (`BookAPI.m:144-169`); lock-serialized DB access (`NSRecursiveLock`); `SO_REUSEADDR`, `PORT`/`BOOKS_DB` env overrides.

## Build & Test

Not re-run — scores read from `scores.json`.

```text
scores.json: test_coverage=1.0  code_quality=1.0  defect_rate=1.0
_agent_stdout.log: "make test passes — 20/20 unit tests plus 10/10 live HTTP integration checks"
```

test_coverage=1.0 ⇒ the build succeeded and every test executed and passed. Skip detection (grep for skip/xfail/ignore/TODO across *.m, *.sh) found 0.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source + tests, excl. binary/db) | 810 |
| Files (source, tests, build, docs) | 12 |
| Dependencies (third-party) | 0 (Foundation + system sqlite3 only) |
| Tests total | 30 (20 unit + 10 integration) |
| Tests effective | 30 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

Full list in `findings.jsonl`:

1. [low] Makefile test target invokes `./tests/run_integration.sh` but the directory is `Tests/` — resolves on macOS's case-insensitive FS (hence test_coverage=1.0) but would fail `make test` on a case-sensitive filesystem. (`Makefile:34`)

## Reproduce

```bash
cd "experiments/adrianco/experiment-117-muse-rep2-effort/medium/runs/agent=hermes-local_language=objc_model=llamacpp/Muse-Glimmer-1.5-30B-medium_prompt=neutral_stack=q4med/rep1"
cat scores.json                      # stored mechanical scores (no re-run)
grep -rniE "skip|xfail|ignore|TODO" --include="*.m" --include="*.sh" .   # skip detection → 0
# To actually rebuild (not required for this eval):
# make test   # fix Makefile:34 tests/ -> Tests/ first on a case-sensitive FS
```
