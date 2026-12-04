# Evaluation: rest-api-crud · agent=claude-code effort=low language=typescript model=claude-haiku-5-5 prompt=neutral stack=none · rep 1

## Summary

- **Factors:** language=typescript, model=claude-haiku-5-5, agent=claude-code, effort=low, prompt=neutral, stack=none
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list from `rest-api-crud/REQUIREMENTS.json`)
- **Tests:** 10 passed / 0 failed / 0 skipped (10 effective) — from stored `test_coverage=1.0`
- **Build:** pass (not re-run; `test_coverage=1.0` and `defect_rate=1.0` from `scores.json` ⇒ build + tests succeeded)
- **Lint:** n/a — no linter in project; `code_quality=0.717` (stored)
- **Architecture:** `run-summary` skill unavailable in this environment — see Architecture note below
- **Findings:** 6 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 5 info)

## Requirements

Denominator fixed at 12 by the pinned `REQUIREMENTS.json`.

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates (title, author, year, isbn) | ✓ implemented | `src/app.ts:84-89`, `src/db.ts:38-43`; test `tests/api.test.ts:46` |
| R2 | GET /books lists all | ✓ implemented | `src/app.ts:91-94`, `src/db.ts:52-59`; test `tests/api.test.ts:69` |
| R3 | GET /books ?author= filter | ✓ implemented | `src/app.ts:92`, `src/db.ts:55-57` (COLLATE NOCASE); test `tests/api.test.ts:72` |
| R4 | GET /books/{id}, 404 if absent | ✓ implemented | `src/app.ts:96-102`; tests `tests/api.test.ts:52,90` |
| R5 | PUT /books/{id} updates | ✓ implemented | `src/app.ts:104-113`, `src/db.ts:61-67`; test `tests/api.test.ts:56` |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `src/app.ts:115-120`, `src/db.ts:69-72`; test `tests/api.test.ts:61` |
| R7 | SQLite / embedded DB | ✓ implemented | `src/db.ts:1,21-36` — `node:sqlite` `DatabaseSync`, persisted table |
| R8 | JSON responses + correct HTTP codes | ✓ implemented | `src/app.ts:27-43` (`send`/`sendError`), 201/200/204/400/404/405/413/500; tests throughout |
| R9 | Validation: title & author required | ✓ implemented | `src/validation.ts:25-33`; test `tests/api.test.ts:78` (400 + 2 details) |
| R10 | GET /health | ✓ implemented | `src/app.ts:74-82` (pings DB); test `tests/api.test.ts:40` |
| R11 | README with setup/run instructions | ✓ implemented | `README.md` — Setup / Build and run / Test sections |
| R12 | ≥3 unit/integration tests | ✓ implemented | `tests/api.test.ts` — 10 tests; `test_coverage=1.0` |

## Build & Test

Not re-run (per skill step 2 — stored scores stand in). From `scores.json`:

```text
test_coverage = 1.0   # build + all tests passed (test gate)
defect_rate   = 1.0   # build + test succeeded
code_quality  = 0.7167
maintainability = 0.7670
idiomatic     = 0.82
token_efficiency = 0.0974
```

Test command (for reference, not executed here): `npm test` → `tsc -p tsconfig.test.json && node --test dist-test/tests/`. 10 tests across two suites (HTTP integration on an in-memory DB + validation units); 0 skips.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (src + tests, .ts only) | 467 |
| Files (excl. dist-test/node_modules) | 20 |
| Dependencies (devDeps only; 0 runtime) | 2 |
| Tests total | 10 |
| Tests effective | 10 |
| Skip ratio | 0% |
| code_quality (stored) | 0.717 |

## Findings

No critical/high/medium findings. Top items (full list in `findings.jsonl`):

1. [low] Low token efficiency for the delivered scope (`scores.json` token_efficiency=0.0974) — informational, not a code defect
2. [info] 405 Method Not Allowed with `Allow` header for known paths (`src/app.ts:141-143`)
3. [info] Request body size cap returns 413 (`src/app.ts:19,51`)
4. [info] Malformed/empty JSON body returns 400 (`src/app.ts:55-60`)
5. [info] Graceful shutdown on SIGINT/SIGTERM (`src/index.ts:12-19`)

## Architecture

`run-summary` skill unavailable in this environment. Brief manual note: a small layered HTTP service with no runtime dependencies — `index.ts` (bootstrap/shutdown) → `server.ts` (wires `http.Server` to the handler + repo) → `app.ts` (regex router, body parsing, error mapping) → `db.ts` (`BookRepository` over `node:sqlite`) and `validation.ts` (pure input validation). Clean separation; the handler is injectable with a repo, which is what lets the tests run it on an in-memory DB.

## Reproduce

```bash
cd "experiments/adrianco/experiment-99-metaharness-router/rest-api-crud/runs/agent=claude-code_effort=low_language=typescript_model=claude-haiku-5-5_prompt=neutral_stack=none/rep1"
cat scores.json                 # stored build/test/quality scores (not re-run)
cat ../../../REQUIREMENTS.json   # pinned 12-item checklist
npm test                        # optional: re-run build+tests (tsc + node --test)
```
