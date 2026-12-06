# Evaluation: agent=hermes-local language=typescript model=llamacpp/Qwen4-35B-A3B prompt=neutral stack=q4cpp · rep 1

## Summary

- **Factors:** language=typescript, model=llamacpp/Qwen4-35B-A3B, agent=hermes-local, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing
- **Tests:** 16 passed / 0 failed / 0 skipped (16 effective)
- **Build:** pass — `tsc` strict, clean (from `test_coverage=1.0` in scores.json / retort.db)
- **Lint:** code_quality=0.73 (from scores.json) — no separate linter configured
- **Architecture:** `run-summary` skill unavailable in this session; see inline notes below
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info)

All scores read from `scores.json` (no toolchain re-run): `test_coverage=1.0`, `defect_rate=1.0`,
`code_quality=0.733`, `maintainability=0.864`, `idiomatic=0.62`, `token_efficiency=0.021`.
`test_coverage=1.0` ⇒ build + all tests passed.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `src/app.ts:100-108` POST handler → `store.insertBook`; `test/api.test.ts:60` |
| R2 | GET /books lists all books | ✓ implemented | `src/app.ts:80-84`; `src/db.ts:69` `ORDER BY id`; `test/api.test.ts:87` |
| R3 | GET /books ?author= filter | ✓ implemented | `src/db.ts:63-68` `LOWER(author) LIKE ?`; `test/api.test.ts:97` |
| R4 | GET /books/{id} single, 404 if absent | ✓ implemented | `src/app.ts:86-98`; `test/api.test.ts:114,121` |
| R5 | PUT /books/{id} updates | ✓ implemented | `src/app.ts:110-128`; `src/db.ts:85-103` partial update; `test/api.test.ts:127` |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `src/app.ts:130-142` → 204; `test/api.test.ts:160,171` |
| R7 | Data in SQLite / embedded DB | ✓ implemented | `src/db.ts:1` `node:sqlite` `DatabaseSync`, real table at `src/db.ts:27-35`; `test/api.test.ts:185` persistence test |
| R8 | JSON responses + correct status codes | ✓ implemented | 201/200/204/400/404/500 across `src/app.ts`; codes asserted throughout tests |
| R9 | Validation: title & author required | ✓ implemented | `src/app.ts:16-18` requireAll path; `test/api.test.ts:75,82` |
| R10 | GET /health | ✓ implemented | `src/app.ts:76-78` → `{status:'ok'}`; `test/api.test.ts:54` |
| R11 | README with setup/run instructions | ✓ implemented | `README.md` setup/run/test/API sections |
| R12 | ≥ 3 unit/integration tests | ✓ implemented | 16 tests in `test/api.test.ts`; `test_coverage=1.0` |

Prompt factor (`neutral`): asks only for tests demonstrating the requirements — satisfied by the 16-test suite; no additional checkable `P*` instructions.

## Build & Test

Not re-run — stored scores used per skill guidance.

```text
# build (tsc strict) — PASS, inferred from test_coverage=1.0
npm run build
```

```text
# npm test — node:test runner, 16/16 pass (test_coverage=1.0, defect_rate=1.0)
# Integration tests spin a real HTTP server on an ephemeral port
# backed by an isolated temp SQLite DB; 0 skipped.
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source + test) | 462 (src 272, test 190) |
| Files (excl. node_modules) | 19 |
| Dependencies | 5 (1 runtime: express; 4 dev) |
| Tests total | 16 |
| Tests effective | 16 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

All findings are informational (no defects). Full list in `findings.jsonl`:

1. [info] E1 — Validation beyond spec: unknown-field rejection, year-range check, malformed-JSON 400 handler
2. [info] E2 — Partial PUT with explicit-null clearing of optional fields
3. [info] R7-note — SQLite via Node built-in `node:sqlite` (requires Node ≥ 22.5; machine runs v26)

## Reproduce

```bash
cd "experiments/adrianco/experiment-100-qwen4-35b/rest-api-crud-llamacpp-deepen/runs/agent=hermes-local_language=typescript_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                 # stored mechanical scores (no re-run)
grep -rEc "^test\(" test/*.ts   # 16 tests
grep -rEc "\.skip\(|xit\(|xdescribe\(|it\.todo\(" test/  # 0 skips
# optional, from a writable copy: npm install && npm run build && npm test
```
