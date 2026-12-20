# Evaluation: hermes-local · typescript · llamacpp/Muse-Glimmer-1.5-30B · neutral · q4cpp · rep 1

## Summary

- **Factors:** language=typescript, agent=hermes-local, model=llamacpp/Muse-Glimmer-1.5-30B, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 8 passed / 0 failed / 0 skipped (8 effective)
- **Build:** pass — `test_coverage=1.0` from scores.json (build + tests ran clean)
- **Lint:** n/a — `code_quality=0.733` from scores.json (no lint gate re-run)
- **Architecture:** see `summary/index.md`
- **Findings:** 2 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 2 info)

Scores read from `scores.json` (inline gate output — not re-run): `test_coverage=1.0`, `defect_rate=1.0`, `code_quality=0.733`, `maintainability=0.850`, `idiomatic=0.62`, `token_efficiency=0.0149`.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `src/app.ts:56` handler → `src/store.ts:63` `create`; test `src/app`/`books.test.ts:39` asserts 201 |
| R2 | GET /books lists all | ✓ implemented | `src/app.ts:77` → `store.list()` `src/store.ts:74`; test `books.test.ts:62` |
| R3 | GET /books ?author= filter | ✓ implemented | `src/store.ts:74-84` case-insensitive escaped `LIKE`; test `books.test.ts:69` |
| R4 | GET /books/{id} single + 404 | ✓ implemented | `src/app.ts:82-87` (404 on unknown/non-numeric); test `books.test.ts:77` |
| R5 | PUT /books/{id} updates | ✓ implemented | `src/app.ts:89-115` partial merge → `store.update` `src/store.ts:96`; test `books.test.ts:87` |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `src/app.ts:117-123` → `store.delete` `src/store.ts:112`; test `books.test.ts:116` |
| R7 | Data stored in SQLite | ✓ implemented | `src/store.ts:1,51` `node:sqlite` `DatabaseSync`, persistent file via `DB_PATH` |
| R8 | JSON responses + status codes | ✓ implemented | 201/200/204/400/404/500 across `src/app.ts`; JSON error shape `{error}` |
| R9 | Validation: title+author required | ✓ implemented | `src/app.ts:19-26,60-66` `checkString(...,true)`; test `books.test.ts:55` |
| R10 | GET /health | ✓ implemented | `src/app.ts:52-54` returns `{status:"ok"}`; test `books.test.ts:33` |
| R11 | README with setup/run | ✓ implemented | `README.md` — Setup/Run/Tests/API sections present |
| R12 | ≥3 tests | ✓ implemented | `test/books.test.ts` 8 `it()` cases; `test_coverage=1.0` |

## Build & Test

Not re-run — stored mechanical scores used per skill policy.

```text
scores.json
test_coverage = 1.0   → build + all tests passed (test gate)
defect_rate   = 1.0   → build+test succeeded
```

Skip scan: `grep -rEn '\.skip\(|xit\(|xdescribe\(|it\.todo\(' src test` → 1 hit, which is a false positive (`xit(` matched `process.exit(` in `src/index.ts:17`). Zero real skipped/disabled tests.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source + test) | 415 |
| Files (excl. node_modules/dist/.git) | 19 |
| Dependencies (prod + dev) | 5 |
| Tests total | 8 |
| Tests effective | 8 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

Top items (full list in `findings.jsonl`):

1. [info] GET /health does not probe DB connectivity — `src/app.ts:52-54` (not a deduction; spec only requires the endpoint)
2. [info] Very low token efficiency (`token_efficiency=0.0149`) — informational for cross-run comparison

No correctness, build, test, or requirement findings. Clean pass.

## Reproduce

```bash
cd "experiments/adrianco/experiment-116-muse-glimmer-15/rest-api-crud/runs/agent=hermes-local_language=typescript_model=llamacpp/Muse-Glimmer-1.5-30B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                      # stored mechanical scores (not re-run)
cat ../../../REQUIREMENTS.json       # pinned 12-item checklist
grep -rEn '\.skip\(|xit\(|xdescribe\(|it\.todo\(' src test   # skip scan
wc -l src/*.ts test/*.ts             # LOC
```
