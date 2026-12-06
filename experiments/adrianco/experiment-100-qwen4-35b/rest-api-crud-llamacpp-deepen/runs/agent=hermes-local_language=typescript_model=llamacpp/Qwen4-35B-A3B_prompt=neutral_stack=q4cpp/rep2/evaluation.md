# Evaluation: Qwen4-35B-A3B · typescript · q4cpp · neutral · rep 2

## Summary

- **Factors:** language=typescript, agent=hermes-local, model=llamacpp/Qwen4-35B-A3B, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 16 passed / 0 failed / 0 skipped (16 effective)
- **Build:** pass (test_coverage=1.0 from scores.json ⇒ `npm run build` + `node --test` succeeded)
- **Lint:** n/a — no linter in this stack; code_quality=0.733 (scores.json)
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 2 info)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `src/app.ts:34`, `src/db.ts:69` create/INSERT |
| R2 | GET /books lists all books | ✓ implemented | `src/app.ts:45`, `src/db.ts:85` list() |
| R3 | GET /books supports ?author= filter | ✓ implemented | `src/app.ts:13` authorFilterFrom, `src/db.ts:88` LIKE |
| R4 | GET /books/{id} single book (404 if absent) | ✓ implemented | `src/app.ts:50-62`; test `tests/api.test.ts:171` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `src/app.ts:65`, `src/db.ts:110` partial update |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `src/app.ts:85`, `src/db.ts:140` returns 204 |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `src/db.ts:1` `node:sqlite` DatabaseSync, real table |
| R8 | JSON responses + correct status codes | ✓ implemented | 201/200/204/400/404/500 throughout `src/app.ts` |
| R9 | Validation: title and author required | ✓ implemented | `src/validation.ts:38-39`; test `tests/api.test.ts:94` |
| R10 | GET /health health check | ✓ implemented | `src/app.ts:29` returns `{status:"ok"}` |
| R11 | README with setup + run instructions | ✓ implemented | `README.md:22` Setup, `:43` Running tests, `:51` API ref |
| R12 | At least 3 unit/integration tests | ✓ implemented | 16 tests in `tests/api.test.ts` (integration + unit) |

## Build & Test

Scores read from `scores.json` (inline gate) — **not re-run** per skill guidance:

```text
test_coverage   = 1.0    ⇒ npm run build + node --test dist/tests/ : all passed
defect_rate     = 1.0    ⇒ build+test succeeded
code_quality    = 0.733
maintainability = 0.803
idiomatic       = 0.8
token_efficiency= 0.0157
```

Test command: `npm test` → `npm run build && node --test dist/tests/`. 16 `it()` across 2
`describe()` blocks (Book API integration over real HTTP on an ephemeral port + BookStore
unit tests). No `.skip`/`xit`/`it.todo` present (the 3 grep hits were `process.exit(` false
positives).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 420 (src) + 282 (tests) = 702 |
| Files (non-artifact) | 13 |
| Dependencies | 4 (express + 3 dev: @types/express, @types/node, typescript) |
| Tests total | 16 |
| Tests effective | 16 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run; passed during scoring) |

## Findings

Full list in `findings.jsonl`. No critical/high/medium items — this is a clean pass.

1. [low] `?author=` filter does not escape SQL LIKE wildcards (`src/db.ts:90`) — parameterised, so no injection, only surprising matches for `%`/`_`.
2. [info] POST /books returns a `Location` header beyond spec (`src/app.ts:41`) — positive.
3. [info] PUT validates body before existence check, so a bad body on a missing id yields 400 not 404 (`src/app.ts:65-82`) — defensible.

## Reproduce

```bash
cd "experiments/adrianco/experiment-100-qwen4-35b/rest-api-crud-llamacpp-deepen/runs/agent=hermes-local_language=typescript_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp/rep2"
cat scores.json                      # stored mechanical scores (build+test already ran)
grep -rE "\bit\(" tests --include="*.ts" | wc -l   # 16 tests
npm test                             # optional: re-run build + node --test
```
