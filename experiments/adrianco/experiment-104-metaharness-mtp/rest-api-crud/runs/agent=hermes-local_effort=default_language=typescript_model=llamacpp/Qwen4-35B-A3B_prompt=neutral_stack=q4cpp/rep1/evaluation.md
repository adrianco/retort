# Evaluation: rest-api-crud · agent=hermes-local model=llamacpp/Qwen4-35B-A3B stack=q4cpp · rep 1

## Summary

- **Factors:** language=typescript, agent=hermes-local, model=llamacpp/Qwen4-35B-A3B, prompt=neutral, stack=q4cpp, effort=default
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list `REQUIREMENTS.json`)
- **Tests:** 32 passed / 0 failed / 0 skipped (32 effective)
- **Build:** pass — from `scores.json` `test_coverage=1.0` (build + all tests passed; `npm test` builds via `tsc` then runs)
- **Lint:** n/a — no linter configured; `code_quality=0.7333` from `scores.json`
- **Architecture:** `run-summary` skill unavailable in this environment — see inline module notes below
- **Findings:** 2 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 2 info)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `src/app.ts:41-49` → `store.create`; `tests/api.test.ts:79` |
| R2 | GET /books lists all | ✓ implemented | `src/app.ts:52-59` → `store.list`; `tests/api.test.ts:145` |
| R3 | GET /books ?author= filter | ✓ implemented | `src/app.ts:53-58`, `src/store.ts:71-83` case-insensitive LIKE; `tests/api.test.ts:165` |
| R4 | GET /books/{id} single (404) | ✓ implemented | `src/app.ts:62-74` (404 at :69); `tests/api.test.ts:185,193` |
| R5 | PUT /books/{id} updates | ✓ implemented | `src/app.ts:77-94` → `store.update`; `tests/api.test.ts:206` |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `src/app.ts:97-108` (204); `tests/api.test.ts:245` |
| R7 | Data stored in SQLite | ✓ implemented | `src/store.ts:1,42-53` `node:sqlite` `DatabaseSync`; file persistence test `tests/store.test.ts:144` |
| R8 | JSON responses + status codes | ✓ implemented | `src/app.ts` 201+Location:48, 200, 204:107, 400:44, 404:70 |
| R9 | Validation: title & author required | ✓ implemented | `src/validation.ts:25-37`; `tests/api.test.ts:99,105,111` |
| R10 | GET /health | ✓ implemented | `src/app.ts:36-38` returns `{status:'ok'}`; `tests/api.test.ts:71` |
| R11 | README with setup/run | ✓ implemented | `README.md` (156 lines): Setup, Run, Test, API reference |
| R12 | ≥3 unit/integration tests | ✓ implemented | 32 tests (22 HTTP + 10 store); `test_coverage=1.0` |

No requirements missing or partial. The agent noted one documented judgment call (bare JSON array vs. envelope) — surfaced as an `info` enhancement, not a deduction.

## Build & Test

```text
# scores.json (computed by retort scorers during the run — not re-run here)
test_coverage = 1.0     # npm test → tsc build + node --test dist/ : 32/32 pass
defect_rate   = 1.0     # build + test succeeded
code_quality  = 0.7333
idiomatic     = 0.82
maintainability = 0.6933
```

```text
# Skip scan (tests/*.ts): .skip / xit / xdescribe / it.todo → 0 matches
32 tests, 0 skipped, 0 failed → 32 effective
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (src only) | 395 (types 21, validation 76, app 136, server 32, store 130) |
| Lines of code (tests) | 438 (api 280, store 158) |
| Files (src + tests) | 7 |
| Dependencies | 4 (express + 3 dev: @types/express, @types/node, typescript) |
| Tests total | 32 |
| Tests effective | 32 |
| Skip ratio | 0% |
| README lines | 156 |

## Findings

Top findings (full list in `findings.jsonl`) — none at or above `low`:

1. [info] GET /books returns a bare JSON array rather than a `{books:[...]}` envelope — documented judgment call (`src/app.ts:58`).
2. [info] JSON body parsed regardless of Content-Type — intentional, tested (`src/app.ts:33`).

## Reproduce

```bash
cd "experiments/adrianco/experiment-104-metaharness-mtp/rest-api-crud/runs/agent=hermes-local_effort=default_language=typescript_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                                  # stored build/test/quality scores (not re-run)
cat ../../../REQUIREMENTS.json                   # pinned 12-requirement checklist
grep -rnE "\.skip\(|xit\(|it\.todo\(" tests/     # skip scan → none
grep -cE "^test\(" tests/*.ts                    # 22 + 10 = 32 tests
# (optional, slow) npm install && npm test        # tsc build + node --test → 32/32
```
