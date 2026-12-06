# Evaluation: swift · hermes-local · llamacpp/Qwen4-35B-A3B · q4cpp · rep 1

## Summary

- **Factors:** language=swift, model=llamacpp/Qwen4-35B-A3B, agent=hermes-local, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 17 passed / 0 failed / 0 skipped (17 effective) — from `test_coverage=1.0`
- **Build:** pass — not re-run (scores.json: `test_coverage=1.0` ⇒ build + all tests passed)
- **Lint:** pass — `code_quality=0.8333` from scores.json
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 4 info — all enhancements)

Scores source: `{run_dir}/scores.json` (inline gate during `retort run`). Build/test/lint were **not** re-run per the evaluate-run skill. The prompt factor is `neutral` (`prompts/neutral.md`), which prescribes no methodology and adds only "include tests" — already covered by R12 — so there are no additional `P*` requirements.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `BookRoutes.swift:36` → `BookStore.create` `BookStore.swift:32`; test `RoutesTests.swift:56` |
| R2 | GET /books lists all books | ✓ implemented | `BookRoutes.swift:23` → `BookStore.list` `BookStore.swift:51`; test `RoutesTests.swift:148` |
| R3 | GET /books supports ?author= filter | ✓ implemented | `BookRoutes.swift:25` query param → `instr(LOWER(author),?)` `BookStore.swift:60`; test `RoutesTests.swift:169` |
| R4 | GET /books/{id} returns a single book | ✓ implemented | `BookRoutes.swift:61`, 404 at :64; test `RoutesTests.swift:186` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `BookRoutes.swift:77` → `BookStore.update` `BookStore.swift:79`; test `RoutesTests.swift:218` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `BookRoutes.swift:110` → `BookStore.delete` `BookStore.swift:94`; test `RoutesTests.swift:270` |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | GRDB `DatabaseQueue` + `CREATE TABLE books` `BookStore.swift:17-27`; persistence test `BookStoreTests.swift:134` |
| R8 | JSON responses with appropriate status codes | ✓ implemented | `response.content.encode` + `.created/.ok/.noContent/.notFound/.badRequest` throughout `BookRoutes.swift`; `errorResponse` :156 |
| R9 | Validation: title and author required | ✓ implemented | `validatedField` `BookRoutes.swift:215` rejects missing/empty; test `RoutesTests.swift:102` |
| R10 | GET /health health-check endpoint | ✓ implemented | `BookRoutes.swift:14` returns `{"status":"ok"}`; test `RoutesTests.swift:44` |
| R11 | README.md with setup and run instructions | ✓ implemented | `README.md` — Setup & Run, env config, test instructions |
| R12 | At least 3 unit/integration tests | ✓ implemented | 17 `@Test` functions (8 store + 9 route); `test_coverage=1.0` |

## Build & Test

Not re-run (scores already computed and stored — evaluate-run skill step 2).

```text
scores.json
test_coverage = 1.0   ⇒ swift build succeeded AND all tests passed
defect_rate   = 1.0   ⇒ build + test succeeded
code_quality  = 0.8333
maintainability = 0.8812
idiomatic     = 0.85 (haiku-scored)
```

Agent's own stdout (`_agent_stdout.log`) reports `swift test`: 17 tests, all pass, plus a manual end-to-end curl pass against the real binary.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (Swift, source + tests) | 881 |
| Files (excl. build artifacts / harness logs) | 13 |
| Dependencies (SPM packages) | 2 (Vapor, GRDB) |
| Tests total | 17 |
| Tests effective | 17 |
| Skip ratio | 0% |
| Build duration | not re-run |

## Findings

All 4 findings are `info`-level enhancements beyond the spec (no deductions):

1. [info] POST /books returns a `Location` header (`BookRoutes.swift:50`)
2. [info] `?author=` is a wildcard-safe case-insensitive substring match via `instr` (`BookStore.swift:60`)
3. [info] PUT performs a partial update — only provided fields change (`BookRoutes.swift:82-99`)
4. [info] Request body decoded independent of `Content-Type` header (`BookRoutes.swift:203-209`)

## Reproduce

```bash
cd "experiments/adrianco/experiment-100-qwen4-35b/rest-api-crud-llamacpp/runs/agent=hermes-local_language=swift_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                 # stored mechanical scores (build/test/lint)
cat ../../../../REQUIREMENTS.json   # pinned 12-requirement checklist
grep -rc "@Test" Tests/         # 8 + 9 = 17 tests
grep -rnE "\.disabled|\.skip|xit\(" Tests/   # no skips
# Optional full rebuild (slow; not needed — scores.json is authoritative):
# swift test
```
