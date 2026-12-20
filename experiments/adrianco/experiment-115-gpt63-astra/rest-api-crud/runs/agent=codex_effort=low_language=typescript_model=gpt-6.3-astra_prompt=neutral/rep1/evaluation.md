# Evaluation: agent=codex effort=low language=typescript model=gpt-6.3-astra prompt=neutral · rep 1

## Summary

- **Factors:** language=typescript, model=gpt-6.3-astra, agent=codex, effort=low, prompt=neutral, framework=unknown
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list `REQUIREMENTS.json`, R1–R12)
- **Tests:** 4 passed / 0 failed / 0 skipped (4 effective) — `test_coverage=1.0` from `scores.json`
- **Build:** pass — not re-run (`test_coverage=1.0` ⇒ build + all tests passed)
- **Lint:** pass — `code_quality=0.717` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 4 info)

Scores read from `scores.json` (inline gate; not re-run): `test_coverage=1.0`,
`defect_rate=1.0`, `code_quality=0.717`, `maintainability=0.860`, `idiomatic=0.72`,
`token_efficiency=0.0141`. A clean, dependency-free pass; the only findings are
enhancements beyond spec.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `api.ts:56-60` POST → `INSERT ... RETURNING *`, 201 |
| R2 | GET /books lists all books | ✓ implemented | `api.ts:50-53` `SELECT * FROM books ORDER BY id` |
| R3 | GET /books `?author=` filter | ✓ implemented | `api.ts:51-54` `WHERE author = ?`; test `api.test.ts:56` |
| R4 | GET /books/{id} single book (404 if absent) | ✓ implemented | `api.ts:66-69` returns book or `missing()` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `api.ts:70-73` `UPDATE ... RETURNING *` (full replace) |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `api.ts:75-77` `DELETE`, 200/404 on `changes` |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `api.ts:2,30-34` `node:sqlite` `DatabaseSync` + schema |
| R8 | JSON responses + appropriate status codes | ✓ implemented | `api.ts:37-39` `send()`; 201/200/400/404/405/500 used |
| R9 | Input validation: title & author required | ✓ implemented | `api.ts:20-23` non-blank string check; test `api.test.ts:60-69` |
| R10 | GET /health endpoint | ✓ implemented | `api.ts:47` → `200 {status:'ok'}`; test `api.test.ts:31` |
| R11 | README with setup/run instructions | ✓ implemented | `README.md:1-28` setup, run, curl examples, route table |
| R12 | ≥ 3 unit/integration tests | ✓ implemented | `api.test.ts` 4 tests; `test_coverage=1.0` |

Prompt factor `neutral` prescribes no methodology and only asks for tests
demonstrating the requirements — satisfied by the 4 passing tests; no extra `P*`
requirements.

## Build & Test

Build/test not re-run per skill policy — stored mechanical scores stand in:

```text
scores.json
test_coverage=1.0   (build + all tests passed)
defect_rate=1.0     (build+test succeeded)
code_quality=0.7167
```

```text
npm test  →  node --test api.test.ts
4 tests, 0 failures, 0 skipped (per test_coverage=1.0)
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only, api.ts+server.ts+api.test.ts) | 167 |
| Files (excl. build artifacts) | 15 |
| Dependencies (devDependencies; 0 runtime) | 2 |
| Tests total | 4 |
| Tests effective | 4 |
| Skip ratio | 0% |
| Build duration | not re-run |

## Findings

Top findings (full list in `findings.jsonl`) — all info-level enhancements, no deductions:

1. [info] E1 — POST /books sets a `Location` header (`api.ts:59`)
2. [info] E2 — request body capped at 64 KiB (`api.ts:11`)
3. [info] E3 — 405 + `Allow` header on unsupported methods (`api.ts:62,79,81`)
4. [info] I1 — PUT is a full replace (documented + tested), noted for cross-run comparison

## Reproduce

```bash
cd "experiments/adrianco/experiment-115-gpt63-astra/rest-api-crud/runs/agent=codex_effort=low_language=typescript_model=gpt-6.3-astra_prompt=neutral/rep1"
cat scores.json                       # stored mechanical scores (build/test not re-run)
cat ../../REQUIREMENTS.json           # pinned R1–R12 checklist
grep -rE "\.skip\(|xit\(|xdescribe\(|it\.todo\(" . --include="*.ts"   # skip detection → 0
# to actually run: npm ci && npm test   (requires Node >= 24)
```
