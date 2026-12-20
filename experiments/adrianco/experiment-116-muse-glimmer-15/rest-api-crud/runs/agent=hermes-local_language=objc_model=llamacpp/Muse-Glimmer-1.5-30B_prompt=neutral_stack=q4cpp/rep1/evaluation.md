# Evaluation: agent=hermes-local language=objc model=llamacpp/Muse-Glimmer-1.5-30B prompt=neutral stack=q4cpp · rep 1

## Summary

- **Factors:** language=objc, model=llamacpp/Muse-Glimmer-1.5-30B, agent=hermes-local, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing
- **Tests:** 29 passed / 0 failed / 0 skipped (29 effective)
- **Build:** pass — `test_coverage=1.0` (from scores.json; build + all tests passed)
- **Lint:** pass — `code_quality=0.967` (from scores.json); built `-Wall -Wextra` cleanly per agent log
- **Architecture:** see `summary/index.md`
- **Findings:** 1 item in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 1 info)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `BookServer.m:166-177` → `BookStore.m:createBookWithJSON` inserts title/author/year/isbn, returns 201 |
| R2 | GET /books lists all | ✓ implemented | `BookServer.m:156-164` → `BookStore.m:listBooksWithAuthorFilter` |
| R3 | GET /books ?author= filter | ✓ implemented | `BookServer.m:157-162`; `BookStore.m:138-139` `LIKE %x% COLLATE NOCASE` |
| R4 | GET /books/{id}, 404 if absent | ✓ implemented | `BookServer.m:187-191`; `BookStore.m:bookWithID` → 404 on miss |
| R5 | PUT /books/{id} updates | ✓ implemented | `BookServer.m:193-203` → `BookStore.m:updateBookWithID` (full replace, 404 if missing) |
| R6 | DELETE /books/{id} | ✓ implemented | `BookServer.m:204-208` → `BookStore.m:deleteBookWithID` → 204, 404 if missing |
| R7 | SQLite / embedded DB | ✓ implemented | `BookStore.m:1-42` opens sqlite3, `CREATE TABLE books`, prepared statements |
| R8 | JSON responses + status codes | ✓ implemented | `sendJSONTo:`/`sendResponseTo:` `BookServer.m:51-83`; 201/200/204/400/404/405 used |
| R9 | Validation: title+author required | ✓ implemented | `ValidateBookJSON` `BookStore.m:48-62` rejects missing/empty → 400 |
| R10 | GET /health | ✓ implemented | `BookServer.m:149-153` returns `{"status":"ok"}` 200 |
| R11 | README with setup/run | ✓ implemented | `README.md` — endpoints, `make`/`make run`/`make test`, env vars |
| R12 | ≥3 unit/integration tests | ✓ implemented | `Tests.m` 29 `Check()` assertions; `test_coverage=1.0` |

No prompt-factor requirements: `prompts/neutral.md` prescribes no methodology beyond "include tests" (covered by R12).

## Build & Test

Not re-run — stored mechanical scores used (per skill §2).

```text
scores.json: test_coverage=1.0  defect_rate=0.933  code_quality=0.967
             maintainability=0.511  idiomatic=0.5  token_efficiency=0.0145
# test_coverage=1.0 ⇒ `make test` built and all tests passed
```

```text
Agent log (_agent_stdout.log):
"make clean && make test — 29 checks pass (16 store-level + 13 live-server
 HTTP integration tests in Tests.m). make all builds BookAPI cleanly."
Build artifacts present: BookAPI (79912 b), BookAPITests (98048 b) + .dSYM
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source, incl. headers) | 658 (.m: 612, .h: 46) |
| Files (source + Makefile + README) | 8 |
| Dependencies (third-party) | 0 (Foundation + libsqlite3 are system) |
| Tests total | 29 |
| Tests effective | 29 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

Top findings (full list in `findings.jsonl`):

1. [info] Test HTTP client sends `req.length` (char count) not UTF-8 byte count — `Tests.m:32`; harmless since all test payloads are ASCII (author comments on it).

No correctness, security, build, or test-skip findings. This is a clean, fully-conforming run.

## Reproduce

```bash
cd "experiments/adrianco/experiment-116-muse-glimmer-15/rest-api-crud/runs/agent=hermes-local_language=objc_model=llamacpp/Muse-Glimmer-1.5-30B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                 # stored mechanical scores (no re-run)
grep -c '    Check(' Tests.m     # test count: 29
make clean && make test          # rebuild + run tests (optional verification)
```
