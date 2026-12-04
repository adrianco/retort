# Evaluation: agent=codex effort=low language=c model=gpt-6.1-terra prompt=neutral stack=none · rep 1

## Summary

- **Factors:** language=c, model=gpt-6.1-terra, agent=codex, effort=low, prompt=neutral, stack=none
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list `REQUIREMENTS.json`)
- **Tests:** pass (test_coverage=1.0 from scores.json); 17 request assertions in one integration binary / 0 failed / 0 skipped (17 effective)
- **Build:** pass — from scores.json (defect_rate=1.0); not re-run
- **Lint:** pass — code_quality=0.956 from scores.json
- **Architecture:** single-file C HTTP server (`server.c`) over a raw socket, backed by SQLite; validation and JSON (de)serialization delegated to SQLite's JSON1 functions. (run-summary not invoked — trivial 2-file codebase.)
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `server.c:47-50` INSERT returns 201; `tests/test_api.c:33` |
| R2 | GET /books lists all | ✓ implemented | `server.c:40-44`; `tests/test_api.c:37` |
| R3 | GET /books ?author= filter | ✓ implemented | `server.c:42-44` binds author param; `tests/test_api.c:36` |
| R4 | GET /books/{id} single (404 if absent) | ✓ implemented | `server.c:45-46`; `tests/test_api.c:34,40` |
| R5 | PUT /books/{id} updates | ✓ implemented | `server.c:47-50` UPDATE…RETURNING, 404 if absent; `tests/test_api.c:38,42` |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `server.c:51-52` uses `sqlite3_changes` for 200 vs 404; `tests/test_api.c:39,41` |
| R7 | Data stored in SQLite | ✓ implemented | `server.c:68` CREATE TABLE books; all routes query `db` |
| R8 | JSON responses + HTTP status codes | ✓ implemented | `server.c:17-23` sets `application/json`; 201/200/400/404/405/413 used throughout |
| R9 | Validation: title & author required | ✓ implemented | `server.c:29-33` `valid()` → 400; `tests/test_api.c:29-32` |
| R10 | GET /health | ✓ implemented | `server.c:36`; `tests/test_api.c:28` |
| R11 | README with setup/run instructions | ✓ implemented | `README.md` — build, run, PORT/BOOKS_DB env, curl examples |
| R12 | ≥3 unit/integration tests | ✓ implemented | `tests/test_api.c` — 17 request assertions; test_coverage=1.0 |

## Build & Test

Mechanical scores read from `scores.json` (eval ran inline as the gate during `retort run`); build/test/lint **not** re-run per the skill.

```text
scores.json: test_coverage=1.0  defect_rate=1.0  code_quality=0.956
             maintainability=1.0  idiomatic=0.3  token_efficiency=0.0134
```

```text
make test  ->  tests/test_api: "All API tests passed" (test_coverage=1.0)
17 request() assertions covering health, create, validation (4x 400),
get-by-id, author filter, list, update, delete, 404s, 405. No skips.
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 150 (server.c 71, test 46, Makefile 14, README 19) |
| Files | 4 (server.c, tests/test_api.c, Makefile, README.md) |
| Dependencies | 1 external (libsqlite3) |
| Tests total | 17 request assertions (1 binary) |
| Tests effective | 17 |
| Skip ratio | 0% |
| Build duration | not re-run (gated inline) |

## Findings

All 3 findings are informational (none affect correctness or the conformance gate):

1. [info] Robust HTTP parsing beyond spec (405/413/Transfer-Encoding/embedded-NUL) — `server.c:53,59,62,64`
2. [info] Validation performed in SQLite via `json_valid`/`json_type` rather than a hand-rolled parser — `server.c:29-33`
3. [info] Low idiomatic score (0.3): extremely dense, multi-statement-per-line C — `server.c:38,44,50,62`

## Reproduce

```bash
cd "experiments/adrianco/experiment-99-metaharness-router/rest-api-crud/runs/agent=codex_effort=low_language=c_model=gpt-6.1-terra_prompt=neutral_stack=none/rep1"
cat scores.json            # stored mechanical scores (do not re-run the toolchain)
cat REQUIREMENTS.json       # pinned 12-item checklist (../../REQUIREMENTS.json)
make test                   # optional: rebuild + run the integration binary
```
