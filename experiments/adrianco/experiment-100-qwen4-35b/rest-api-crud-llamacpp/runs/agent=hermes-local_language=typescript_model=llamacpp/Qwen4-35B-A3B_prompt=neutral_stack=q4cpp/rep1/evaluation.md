# Evaluation: agent=hermes-local language=typescript model=llamacpp/Qwen4-35B-A3B prompt=neutral stack=q4cpp · rep 1

## Summary

- **Factors:** language=typescript, model=llamacpp/Qwen4-35B-A3B, agent=hermes-local, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list from `REQUIREMENTS.json`)
- **Tests:** 19 passed / 0 failed / 0 skipped (19 effective)
- **Build:** pass — from `scores.json` (`defect_rate=1.0` ⇒ build + tests succeeded; not re-run)
- **Lint:** pass — `code_quality=0.7333` from `scores.json`
- **Coverage:** 55.8% (`test_coverage=0.5582`)
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 2 info)

Scores are read from `{run_dir}/scores.json` (inline-gate case; the run is not yet in `retort.db`). Build/test/lint were **not** re-run, per skill guidance.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `src/routes/books.ts:18-49`; INSERT at `src/repository.ts:25-41` |
| R2 | GET /books lists all books | ✓ implemented | `src/routes/books.ts:52-61`; `src/repository.ts:43-60` |
| R3 | GET /books supports ?author= filter | ✓ implemented | `src/routes/books.ts:53,56`; `WHERE author LIKE` at `src/repository.ts:49-51` (substring match — see findings) |
| R4 | GET /books/{id} returns one book (404 if absent) | ✓ implemented | `src/routes/books.ts:64-82` (404 at :74-76) |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `src/routes/books.ts:85-128`; `src/repository.ts:71-115` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `src/routes/books.ts:131-149`; returns 204 at :145 |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `src/db.ts` better-sqlite3, schema `src/db.ts:29-41` |
| R8 | JSON responses with appropriate status codes | ✓ implemented | 201/200/404/400/204/500 throughout `src/routes/books.ts`, `src/app.ts` |
| R9 | Validation: title and author required | ✓ implemented | `src/routes/books.ts:22-28` (400 on empty/missing) |
| R10 | GET /health health check | ✓ implemented | `src/app.ts:10-12` returns `{status:"ok"}` |
| R11 | README.md with setup and run instructions | ✓ implemented | `README.md` has `## Setup`, `## Run`, `## Tests` sections |
| R12 | At least 3 unit/integration tests | ✓ implemented | 19 tests (`tests/books.test.ts` 18, `tests/health.test.ts` 1); `test_coverage=0.5582>0` |

No prompt-factor requirements: `prompts/neutral.md` prescribes no checkable methodology.

## Build & Test

Not re-run — scores read from `scores.json`:

```text
defect_rate   = 1.0     ⇒ build + all tests passed
test_coverage = 0.5582  ⇒ 55.8% line coverage
code_quality  = 0.7333
maintainability = 0.8652
idiomatic     = 0.8
```

Agent's own log (`_agent_stdout.log`) corroborates: `npm run build (tsc): clean`; `npm test: 19/19 passed`; live smoke test of all endpoints returned correct codes.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (src + tests, .ts) | 635 |
| Source files (excl. artifacts) | 24 total tracked; 8 .ts source/test files |
| Dependencies (deps + devDeps) | 12 |
| Tests total | 19 |
| Tests effective | 19 |
| Skip ratio | 0% |
| Line coverage | 55.8% |

## Findings

Full list in `findings.jsonl`:

1. [low] Line coverage 55.8% despite 19 passing tests — error-catch branches and `server.ts` unexercised (not a spec failure; R12 satisfied)
2. [info] `?author=` filter is a substring LIKE match, not exact equality
3. [info] DB is dependency-injectable and 404/JSON-parse error middleware is explicit (beyond minimal spec)

No critical, high, or medium findings. All 12 pinned requirements implemented with passing tests.

## Reproduce

```bash
cd "experiments/adrianco/experiment-100-qwen4-35b/rest-api-crud-llamacpp/runs/agent=hermes-local_language=typescript_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                    # stored build/test/lint scores (not re-run)
cat ../../../../REQUIREMENTS.json  # pinned 12-requirement checklist
grep -rEc "\b(it|test)\(" tests/*.ts        # test counts: 18 + 1 = 19
grep -rE "\.skip\(|xit\(|xdescribe\(|it\.todo\(" . --include="*.ts" | grep -v node_modules | wc -l   # skips: 0
find src tests -name "*.ts" | xargs wc -l   # 635 LOC
```
