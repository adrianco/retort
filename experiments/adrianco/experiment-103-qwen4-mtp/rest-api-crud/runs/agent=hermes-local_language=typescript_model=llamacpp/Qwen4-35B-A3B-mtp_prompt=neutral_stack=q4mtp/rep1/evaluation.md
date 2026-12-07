# Evaluation: Qwen4-35B-A3B-mtp · typescript · q4mtp · neutral · rep 1

## Summary

- **Factors:** language=typescript, model=llamacpp/Qwen4-35B-A3B-mtp, agent=hermes-local, prompt=neutral, stack=q4mtp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 19 passed / 0 failed / 0 skipped (19 effective)
- **Build:** pass — from `test_coverage=1.0` in `scores.json` (build+test gate)
- **Lint:** n/a — `code_quality=0.7333` (scores.json); no separate lint re-run
- **Architecture:** see [`summary/index.md`](summary/index.md)
- **Findings:** 5 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 5 info — all enhancements/notes)

Stored scores (from `scores.json`, not re-run): test_coverage=1.0, defect_rate=1.0, code_quality=0.7333, maintainability=0.5974, idiomatic=0.8, token_efficiency=0.0187.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `src/app.ts:121` create handler → `store.create`; test `src/../books.test.ts:98` |
| R2 | GET /books lists all books | ✓ implemented | `src/app.ts:102`; `store.list`; test `books.test.ts:173` |
| R3 | GET /books supports ?author= filter | ✓ implemented | `src/app.ts:103-117`; `store.ts:68-83` LIKE filter; test `books.test.ts:186` |
| R4 | GET /books/{id} returns one book (404 if absent) | ✓ implemented | `src/app.ts:136-146`; tests `books.test.ts:216,222` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `src/app.ts:149-168`; `store.update`; tests `books.test.ts:229,273` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `src/app.ts:171-181`; `store.delete`; tests `books.test.ts:282,295` |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `src/store.ts:1` `node:sqlite` DatabaseSync; `store.ts:40-48` CREATE TABLE |
| R8 | JSON responses with appropriate status codes | ✓ implemented | 201+Location, 200, 204, 400, 404 throughout `src/app.ts`; central JSON error handler `app.ts:189` |
| R9 | Validation: title and author required | ✓ implemented | `src/app.ts:29-75` validateBookInput; tests `books.test.ts:131,138` |
| R10 | GET /health health-check | ✓ implemented | `src/app.ts:97-99`; test `books.test.ts:90` |
| R11 | README.md with setup/run instructions | ✓ implemented | `README.md` (setup, run, test, env config, API reference with curl) |
| R12 | At least 3 unit/integration tests | ✓ implemented | 19 tests in `test/books.test.ts`; `test_coverage=1.0` |

No prompt-factor requirements: `prompts/neutral.md` prescribes no methodology, only "include tests" — satisfied by R12.

## Build & Test

Not re-run — stored scores used per skill policy.

```text
scores.json: test_coverage=1.0  defect_rate=1.0   (build + 19/19 tests pass)
package.json test script: npm run build && node --test dist/test/
agent stdout: "npm test — 19/19 pass"; clean strict compile; live curl smoke test of every endpoint
```

Skip scan: 0 real skips. (`grep` matched `process.exit(` in `src/server.ts` as false positives for `xit(`; no `.skip`/`xit`/`xdescribe`/`it.todo` in tests.)

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 366 (src: app 208, store 130, server 28) |
| Lines of code (tests) | 306 |
| Files (excl. node_modules/.git) | 19 |
| Dependencies (prod + dev) | 4 (express, @types/express, @types/node, typescript) |
| Tests total | 19 |
| Tests effective | 19 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

All findings are info-level — no defects. Top items (full list in `findings.jsonl`):

1. [info] E2 — Validation exceeds spec: year-integer, isbn non-empty, malformed-JSON→400
2. [info] E1 — ?author= is case-insensitive substring with LIKE-wildcard escaping
3. [info] E3 — Dependency-injected store → isolated `:memory:` DB per test
4. [info] E4 — POST returns Location header; graceful SIGINT/SIGTERM shutdown
5. [info] N1 — PUT full-replacement semantics (omitted year/isbn cleared), documented in README

## Reproduce

```bash
cd "experiments/adrianco/experiment-103-qwen4-mtp/rest-api-crud/runs/agent=hermes-local_language=typescript_model=llamacpp/Qwen4-35B-A3B-mtp_prompt=neutral_stack=q4mtp/rep1"
cat scores.json                                    # stored build/test/quality scores
cat ../../../../REQUIREMENTS.json                  # pinned 12-requirement checklist
grep -cE "^test\(" test/books.test.ts              # 19 tests
# Build/test NOT re-run (test_coverage=1.0 authoritative); to verify independently:
# npm install && npm test
```
