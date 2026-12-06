# Evaluation: agent=hermes-local language=objc model=llamacpp/Qwen4-35B-A3B prompt=neutral stack=q4cpp · rep 2

## Summary

- **Factors:** language=objc, model=llamacpp/Qwen4-35B-A3B, agent=hermes-local, prompt=neutral, stack=q4cpp (framework=unknown)
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 15 passed / 0 failed / 0 skipped (15 effective) — `test_coverage=1.0` from `scores.json`
- **Build:** pass (not re-run; `test_coverage=1.0` ⇒ build + tests succeeded)
- **Lint:** pass — `code_quality=1.0` from `scores.json`; agent reports clean `-Wall -Wextra`
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `src/BookAPI.m:105` handleCreateBook → `BookStore addBook:` `src/BookStore.m:111`; 201+Location |
| R2 | GET /books lists all | ✓ implemented | `src/BookAPI.m:85` handleListBooks → `allBooks` `src/BookStore.m:72` |
| R3 | GET /books ?author= filter | ✓ implemented | `src/BookAPI.m:86-89` → `booksByAuthor:` `src/BookStore.m:77` (LIKE, escaped) |
| R4 | GET /books/{id}, 404 if absent | ✓ implemented | `src/BookAPI.m:126` handleGetBook; 404 via `src/BookAPI.m:170` |
| R5 | PUT /books/{id} updates | ✓ implemented | `src/BookAPI.m:137` → `updateBook:withBook:` `src/BookStore.m:149` |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `src/BookAPI.m:157` → `deleteBook:` `src/BookStore.m:196`; 204 |
| R7 | SQLite / embedded DB | ✓ implemented | `src/BookStore.m:3,19,30` sqlite3_open + CREATE TABLE books; persistence test `tests/StoreTests.m:163` |
| R8 | JSON + appropriate status codes | ✓ implemented | `setBodyWithJSONObject`; 201/200/204/400/404/405 across `src/BookAPI.m`; `tests/APITests.m` asserts codes |
| R9 | title & author required (400) | ✓ implemented | `src/BookAPI.m:207-214`, `src/BookStore.m:227-237`; `tests/APITests.m:113-123` |
| R10 | GET /health | ✓ implemented | `src/BookAPI.m:36-44` returns `{"status":"ok"}` 200 |
| R11 | README with setup/run | ✓ implemented | `README.md` (build/run/flags/endpoints/design notes) |
| R12 | ≥3 unit/integration tests | ✓ implemented | 15 tests (`tests/StoreTests.m` 7, `tests/APITests.m` 8); `test_coverage=1.0` |

## Build & Test

Not re-run — stored scores stand in (per skill step 2):

```text
scores.json: {"code_quality":1.0,"test_coverage":1.0,"defect_rate":1.0,
              "maintainability":0.700,"idiomatic":0.82,"token_efficiency":0.0136}
```

```text
make test  (per agent log)
15 tests run, 0 failed checks   → test_coverage=1.0
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (.m/.h, src+tests) | 1803 |
| Files (src+tests) | 16 |
| Dependencies | 0 third-party (Foundation + libsqlite3 + BSD sockets) |
| Tests total | 15 |
| Tests effective | 15 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

No correctness, requirement, or test-skip findings. Three info-level notes only:

1. [info] `?author=` is a case-insensitive substring (LIKE) match, not exact — `src/BookStore.m:77`
2. [info] Extra `GET /` index route beyond spec — `src/BookAPI.m:23`
3. [info] Validation + status codes verified end-to-end — `tests/APITests.m:113`

## Reproduce

```bash
cd "experiments/adrianco/experiment-100-qwen4-35b/rest-api-crud-llamacpp-deepen/runs/agent=hermes-local_language=objc_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp/rep2"
cat scores.json                 # stored mechanical scores (build/test/lint)
cat ../../../../REQUIREMENTS.json   # pinned 12-requirement checklist
# build/test (optional, not required for scoring):
make test                       # 15 tests, 0 failed checks
```
