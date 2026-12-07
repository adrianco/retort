# Evaluation: rest-api-crud · agent=hermes-local model=llamacpp/Qwen4-35B-A3B stack=q4cpp prompt=neutral · rep 1

## Summary

- **Factors:** language=typescript, agent=hermes-local, model=llamacpp/Qwen4-35B-A3B, stack=q4cpp, prompt=neutral, effort=default
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 24 passed / 0 failed / 0 skipped (24 effective)
- **Build:** pass — `tsc` strict (test_coverage=1.0 from scores.json)
- **Lint:** code_quality=0.733 (from scores.json; no separate linter in stack)
- **Architecture:** `run-summary` skill unavailable in this session; see source notes below
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info)

## Requirements

Pinned checklist from `rest-api-crud/REQUIREMENTS.json` (fixed denominator = 12).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates (title, author, year, isbn) | ✓ implemented | `src/app.ts:91` create route; `src/db.ts:71` insert; test `test/books.test.ts:69` |
| R2 | GET /books lists all | ✓ implemented | `src/app.ts:86`; `src/db.ts:43`; test `:134` |
| R3 | GET /books ?author= filter | ✓ implemented | `src/app.ts:87`; `src/db.ts:52` LIKE w/ escaping; test `:146` |
| R4 | GET /books/{id} (404 if absent) | ✓ implemented | `src/app.ts:101`; test `:164`, `:172` (404) |
| R5 | PUT /books/{id} updates | ✓ implemented | `src/app.ts:115`; `src/db.ts:82`; test `:184`, `:210` (404) |
| R6 | DELETE /books/{id} | ✓ implemented | `src/app.ts:134`; `src/db.ts:91`; test `:223` |
| R7 | SQLite / embedded DB | ✓ implemented | `src/db.ts:1` `node:sqlite` DatabaseSync; persistence test `:249` |
| R8 | JSON + appropriate status codes | ✓ implemented | 201/200/204/400/404 across `src/app.ts:82-160` |
| R9 | Validation: title & author required | ✓ implemented | `src/app.ts:30-40`; tests `:94`, `:102`, `:109` |
| R10 | GET /health | ✓ implemented | `src/app.ts:82`; test `:61` |
| R11 | README with setup/run | ✓ implemented | `README.md` setup/run/test + API curl examples |
| R12 | ≥3 unit/integration tests | ✓ implemented | 24 tests in `test/books.test.ts`; test_coverage=1.0 |

## Build & Test

Scores read from `scores.json` (eval ran inline as a gate during `retort run`; **build/test not re-run**):

```text
test_coverage   = 1.0    # build + all tests passed (test gate)
defect_rate     = 1.0    # build+test succeeded
code_quality    = 0.7333
maintainability = 0.7532
idiomatic       = 0.82
token_efficiency= 0.00865
```

Agent self-report (`_agent_stdout.log`): `npm run build` clean `tsc` compile; `npm test` 24/24 pass; live curl smoke test of compiled server across all endpoints.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source: src/) | 291 (app 162, db 108, server 21) |
| Lines of code (tests) | 293 |
| Files (source + test) | 4 (`src/app.ts`, `src/db.ts`, `src/server.ts`, `test/books.test.ts`) |
| Dependencies | 4 (express + @types/express, @types/node, typescript) |
| Tests total | 24 |
| Tests effective | 24 |
| Skip ratio | 0% |

## Findings

No deductions — 3 info-level enhancements beyond spec (full list in `findings.jsonl`):

1. [info] Author filter escapes LIKE wildcards (`src/db.ts:52`)
2. [info] Malformed-JSON → 400 and unknown-route → JSON 404 handling (`src/app.ts:148-160`)
3. [info] DI of BookStore enables isolated per-test DBs (`src/app.ts:78`)

## Reproduce

```bash
cd "experiments/adrianco/experiment-102-metaharness-timebudget/rest-api-crud/runs/agent=hermes-local_effort=default_language=typescript_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                       # stored mechanical scores (build/test not re-run)
cat ../../../../../REQUIREMENTS.json   # pinned 12-item checklist
# optional, full toolchain (Node >=23.6):
#   npm install && npm run build && npm test
```
