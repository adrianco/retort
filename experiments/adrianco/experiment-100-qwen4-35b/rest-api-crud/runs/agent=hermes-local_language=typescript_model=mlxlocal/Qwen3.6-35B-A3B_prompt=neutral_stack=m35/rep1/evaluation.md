# Evaluation: agent=hermes-local_language=typescript_model=mlxlocal/Qwen3.6-35B-A3B_prompt=neutral_stack=m35 · rep 1

## Summary

- **Factors:** language=typescript, model=mlxlocal/Qwen3.6-35B-A3B, agent=hermes-local, prompt=neutral, stack=m35 (framework: Express 5 + better-sqlite3)
- **Status:** ok (`_meta.json` succeeded=true)
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`); prompt P1 implemented
- **Tests:** 20 passed / 0 failed / 0 skipped (20 effective). The passed count is taken from the 20 `it(...)` blocks and the agent's report, and is consistent with defect_rate=1.0.
- **Build:** pass (defect_rate=1.0, test_coverage=0.8795 from `scores.json`; not re-run)
- **Lint:** pass with notes (code_quality=0.733, maintainability=0.559, idiomatic=0.82)
- **Architecture:** see `summary/index.md`
- **Findings:** 5 items in `findings.jsonl` (0 critical, 0 high, 1 medium, 2 low, 2 info)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates (title, author, year, isbn) | ✓ implemented | `src/app.ts:32-64`; test "creates a book with all fields" |
| R2 | GET /books lists all | ✓ implemented | `src/app.ts:68-83`; test "returns all books" |
| R3 | ?author= filter | ✓ implemented | `src/app.ts:74-76` (exact match); test "filters books by author" |
| R4 | GET /books/{id} (404 if absent) | ✓ implemented | `src/app.ts:87-101`; tests "returns a book by id" and "returns 404 for non-existent book" |
| R5 | PUT /books/{id} updates | ✓ implemented | `src/app.ts:105-149` (partial update); tests "updates a book" and "partially updates" |
| R6 | DELETE /books/{id} | ✓ implemented | `src/app.ts:153-168` (200 + deleted body); test "deletes a book" verifies a 404 afterwards |
| R7 | SQLite persistence | ✓ implemented | `src/db.ts` better-sqlite3, file `books.db` |
| R8 | JSON + correct status codes | ✓ implemented | 201/200/400/404/409/500 across `src/app.ts` |
| R9 | title/author required (400) | ✓ implemented | `src/app.ts:36-41`; tests for a missing or empty title and a missing author |
| R10 | GET /health | ✓ implemented | `src/app.ts:26-28`; test "returns 200 with status ok" |
| R11 | README setup/run | ✓ implemented | `README.md` covers install, build, start, test and curl examples |
| R12 | ≥3 tests | ✓ implemented | `tests/app.test.ts` has 20 tests; test_coverage=0.8795 |
| P1 | (neutral prompt) include tests demonstrating the requirements | ✓ implemented | Every endpoint and the validation path are covered by tests |

Enhancements beyond the spec: ISBN UNIQUE → 409, partial PUT, 400 for a non-numeric id, JSON 404/500 handlers, WAL mode.

## Build & Test

The build and tests were not re-run, per the skill. The stored scores are taken from `scores.json`:

```text
test_coverage=0.8795  defect_rate=1.0  code_quality=0.7333  maintainability=0.5590  idiomatic=0.82  token_efficiency=0.0100
```

Agent's own report (`_agent_stdout.log`): "`npm run build` compiles to `dist/`, `npm test` runs 20 passing tests".

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 212 (`src/*.ts`) + 217 test |
| Files | 23 (excluding summary/, _judge/, .swarm/) |
| Dependencies | 11 (2 runtime, 9 dev) |
| Tests total | 20 |
| Tests effective | 20 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

Top 5 by severity (full list in `findings.jsonl`):

1. [medium] The test suite runs against, wipes and deletes the production SQLite file (`src/db.ts:5`, `tests/app.test.ts:7,11,22-24`).
2. [low] year and isbn are not type-validated (`src/app.ts:52-53,130-131`).
3. [low] Compiled test artifacts were left in `tests/` (`app.test.js`, `.d.ts`, `.map`).
4. [info] Stored maintainability (0.559) and code_quality (0.733) scores are moderate, partly from duplicated id-parse/lookup code.
5. [info] Enhancements beyond the spec (ISBN 409, partial PUT, 404/500 handlers).

## Reproduce

```bash
cd "<run_dir>"
cat scores.json stack.json _meta.json
cat ../../../../REQUIREMENTS.json   # experiment-level pinned list
grep -rnE "\.skip\(|xit\(|xdescribe\(|it\.todo\(" tests/app.test.ts | wc -l   # 0
grep -c "it('" tests/app.test.ts                                              # 20
# npm ci && npm test   # only if re-verification is needed
```
