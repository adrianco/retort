# Evaluation: typescript · hermes-local · Muse-Glimmer-1.5-30B-medium · q4med · rep 1

## Summary

- **Factors:** language=typescript, model=llamacpp/Muse-Glimmer-1.5-30B-medium, agent=hermes-local, prompt=neutral, stack=q4med
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list from `REQUIREMENTS.json`)
- **Tests:** 8 passed / 0 failed / 0 skipped (8 effective) — from `test_coverage=1.0`
- **Build:** pass (not re-run; `test_coverage=1.0` in `scores.json` ⇒ `npm run build` + tests succeeded)
- **Lint:** n/a — `code_quality=0.733` (scores.json)
- **Architecture:** see `summary/index.md`
- **Findings:** 2 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 2 info)

Stored scores (`scores.json`): `test_coverage=1.0`, `defect_rate=1.0`, `code_quality=0.733`, `maintainability=0.701`, `idiomatic=0.72`, `token_efficiency=0.0107`.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `src/app.ts:14` + `src/store.ts:52` INSERT; test `tests/books.test.js:38` |
| R2 | GET /books lists all books | ✓ implemented | `src/app.ts:25` + `src/store.ts:62`; test `:47` |
| R3 | GET /books supports ?author= filter | ✓ implemented | `src/app.ts:26` + `src/store.ts:63-68` LIKE; test `:52` |
| R4 | GET /books/{id} returns one book (404 if absent) | ✓ implemented | `src/app.ts:30-36`; test `:70` incl. 404 |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `src/app.ts:38-52` + `src/store.ts:82`; test `:77` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `src/app.ts:54-58` + `src/store.ts:95`; test `:88` (204 then 404) |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `src/store.ts:1` `node:sqlite` `DatabaseSync`; persistence test `:94` |
| R8 | JSON responses with correct HTTP status codes | ✓ implemented | 201/200/204/400/404/500 throughout `src/app.ts` |
| R9 | Validation: title and author required | ✓ implemented | `src/app.ts:15-20` + `validateBody` `:93-103`; test `:63` |
| R10 | GET /health health-check endpoint | ✓ implemented | `src/app.ts:10-12`; test `:32` |
| R11 | README.md with setup and run instructions | ✓ implemented | `README.md` — Setup/Run/Test/API sections |
| R12 | At least 3 unit/integration tests | ✓ implemented | `tests/books.test.js` — 8 tests, `test_coverage=1.0` |

No prompt-factor requirements: `prompt=neutral` is retort's baseline instruction, not an extra checkable spec file.

## Build & Test

Not re-run per the skill — stored scores stand in:

```text
scores.json: {"test_coverage": 1.0, "defect_rate": 1.0, "code_quality": 0.733, ...}
# test_coverage=1.0 ⇒ `npm test` (= tsc build + node --test tests/) built clean and all tests passed
```

```text
tests/books.test.js — 8 tests, 0 skipped (grep for .skip/xit/xdescribe/it.todo = 0)
Agent's own log: "npm test — build clean, 8/8 tests pass" (_agent_stdout.log)
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 239 (app 120 + store 107 + server 12) |
| Test LOC | 108 |
| Files (source + tests) | 4 |
| Dependencies | 4 (express + 3 dev) |
| Tests total | 8 |
| Tests effective | 8 |
| Skip ratio | 0% |
| code_quality | 0.733 |
| maintainability | 0.701 |
| idiomatic | 0.72 |
| token_efficiency | 0.0107 |

## Findings

Full list in `findings.jsonl`. No defects; both findings are info-level enhancements:

1. [info] Dependency-injected store enables `:memory:` SQLite in tests (`src/app.ts:6`, `tests/books.test.js:11`)
2. [info] Robust error handling beyond spec: LIKE-wildcard escaping, malformed-JSON→400, JSON 404 fallback (`src/store.ts:65`, `src/app.ts:61-69`)

## Reproduce

```bash
cd "experiments/adrianco/experiment-117-muse-rep2-effort/medium/runs/agent=hermes-local_language=typescript_model=llamacpp/Muse-Glimmer-1.5-30B-medium_prompt=neutral_stack=q4med/rep1"
cat scores.json                                   # stored mechanical scores (test_coverage=1.0)
cat ../../../../../REQUIREMENTS.json 2>/dev/null || cat ../../../../REQUIREMENTS.json  # pinned 12-req checklist (at experiment medium/ dir)
grep -rE "\.skip\(|xit\(|xdescribe\(|it\.todo\(" . --include="*.ts" --include="*.js" | grep -v node_modules | wc -l  # 0 skips
```
