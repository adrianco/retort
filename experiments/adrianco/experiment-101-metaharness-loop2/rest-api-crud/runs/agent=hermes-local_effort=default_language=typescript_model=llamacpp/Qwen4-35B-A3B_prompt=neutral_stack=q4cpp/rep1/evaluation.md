# Evaluation: rest-api-crud · agent=hermes-local model=llamacpp/Qwen4-35B-A3B stack=q4cpp prompt=neutral · rep 1

## Summary

- **Factors:** language=typescript, agent=hermes-local, model=llamacpp/Qwen4-35B-A3B, stack=q4cpp, prompt=neutral, effort=default
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list `REQUIREMENTS.json`, R1–R12)
- **Tests:** 29 passed / 0 failed / 0 skipped (29 effective) — from `scores.json` test_coverage=1.0
- **Build:** pass (tsc, strict ESM) — not re-run; `test_coverage=1.0` in `scores.json` implies build+tests green
- **Lint:** n/a — no linter configured; code_quality=0.733 from `scores.json`
- **Architecture:** store (SQLite via `node:sqlite`) ← app (Express 5 factory) ← server (entry); validation + shared types as separate modules. `run-summary` skill not available in this session; architecture summarized inline here.
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info — all beyond-spec enhancements, no deductions)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books create (title, author, year, isbn) | ✓ implemented | `src/app.ts:43`; `src/store.ts:67 create`; test `api.test.ts:73` |
| R2 | GET /books lists all | ✓ implemented | `src/app.ts:36`; `src/store.ts:85 list`; test `api.test.ts:160` |
| R3 | GET /books ?author= filter | ✓ implemented | `src/app.ts:37-40`; `src/store.ts:86-94` (case-insensitive substring); test `api.test.ts:173` |
| R4 | GET /books/{id} single (404 if absent) | ✓ implemented | `src/app.ts:61`; `sendNotFound` at `:68`; tests `api.test.ts:206,218` |
| R5 | PUT /books/{id} update | ✓ implemented | `src/app.ts:75`; `src/store.ts:105 update` (merge-patch); tests `api.test.ts:231` |
| R6 | DELETE /books/{id} delete | ✓ implemented | `src/app.ts:102`; `src/store.ts:126 remove`; test `api.test.ts:309` (204 + re-GET 404) |
| R7 | Data in SQLite / embedded DB | ✓ implemented | `src/store.ts:1,53` `node:sqlite` `DatabaseSync`, file-backed; test `store.test.ts:40` persistence across reopen |
| R8 | JSON responses + correct status codes | ✓ implemented | 201/200/204/400/404/409/500 throughout `src/app.ts`; JSON-only 404 + error handler `:116-136` |
| R9 | Validation: title & author required | ✓ implemented | `src/validation.ts:88 parseCreateBook`, `parseRequiredString:13`; tests `api.test.ts:108,116,123` |
| R10 | GET /health | ✓ implemented | `src/app.ts:32` returns `{status:'ok'}` 200; test `api.test.ts:63` |
| R11 | README with setup/run instructions | ✓ implemented | `README.md` (setup, run, API reference, curl examples) |
| R12 | ≥3 unit/integration tests | ✓ implemented | 29 tests across `test/store.test.ts` (5) + `test/api.test.ts` (24); 0 skipped |

Prompt factor `neutral` prescribes no methodology and adds no checkable instructions beyond "include tests" (satisfied by R12), so no `P*` requirements apply.

## Build & Test

Not re-run per skill guidance — mechanical scores read from `scores.json`:

```text
scores.json: test_coverage=1.0  defect_rate=1.0  code_quality=0.733
             maintainability=0.806  idiomatic=0.8  token_efficiency=0.033
```

`test_coverage=1.0` ⇒ `npm test` (tsc build + `node --test dist/test/`) built clean and all 29 tests passed. Agent's own log corroborates: "npm test → build clean, 29/29 tests pass, 0 fail" plus a live server smoke test.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source + tests) | 941 |
| Source files (src/) | 5 (types, store, validation, app, server) |
| Test files (test/) | 2 |
| Dependencies (prod + dev) | 4 (express; @types/express, @types/node, typescript) |
| Tests total | 29 |
| Tests effective | 29 |
| Skip ratio | 0% |
| token_efficiency | 0.033 (low — large session; expected for a local 35B agent) |

## Findings

No deductions. Three info-level, beyond-spec enhancements (full list in `findings.jsonl`):

1. [info] E1 — Duplicate ISBN handled with 409 (`src/store.ts:5`, `src/app.ts:53,94`)
2. [info] E2 — Graceful shutdown + JSON-only 404/error handling (`src/server.ts:21`, `src/app.ts:116-136`)
3. [info] E3 — Store injected behind `BookStore` interface for testability (`src/store.ts:17`, `src/app.ts:28`)

## Reproduce

```bash
cd "experiments/adrianco/experiment-101-metaharness-loop2/rest-api-crud/runs/agent=hermes-local_effort=default_language=typescript_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                         # mechanical scores (build/test not re-run)
cat ../../../../../REQUIREMENTS.json     # pinned R1–R12 checklist
grep -rhoE "(^|\s)test\(" test/ | wc -l  # 29 tests
grep -rE "\.skip\(|xit\(|xdescribe\(|it\.todo\(" test/ --include="*.ts" | wc -l  # 0 skips
# Optional full rerun: npm install && npm test
```
