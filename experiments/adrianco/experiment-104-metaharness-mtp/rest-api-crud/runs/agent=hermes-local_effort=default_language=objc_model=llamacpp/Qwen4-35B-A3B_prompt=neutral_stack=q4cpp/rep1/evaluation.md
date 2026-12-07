# Evaluation: objc · llamacpp/Qwen4-35B-A3B · q4cpp · neutral · rep 1

## Summary

- **Factors:** language=objc, agent=hermes-local, model=llamacpp/Qwen4-35B-A3B, prompt=neutral, stack=q4cpp, effort=default
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing
- **Tests:** 85 checks / 0 failed / 0 skipped (5 test suites, 85 effective)
- **Build:** pass (test_coverage=1.0 from scores.json ⇒ build + all tests passed)
- **Lint:** pass — code_quality=1.0 from scores.json (built with `-Wall -Wextra`, 0 warnings reported)
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 4 info — all enhancements)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `src/BookAPI.m:124` handleCreateBook → `src/BookStore.m:371` createBook; tested in TestAPIRoutingAndValidation / TestIntegrationOverHTTP |
| R2 | GET /books lists all books | ✓ implemented | `src/BookAPI.m:80` GET → `booksFilteredByAuthor:nil`; returns `{books:[...]}` |
| R3 | GET /books supports ?author= filter | ✓ implemented | `src/BookAPI.m:81-84`; `src/BookStore.m:453` case-insensitive WHERE; TestStoreAuthorFilter |
| R4 | GET /books/{id} returns one book (404 if absent) | ✓ implemented | `src/BookAPI.m:102-106`; missing→404, non-integer id→400 |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `src/BookAPI.m:144` handleUpdateBook → `src/BookStore.m:501` updateBook (merges fields, 404 if absent) |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `src/BookAPI.m:112-117` → `src/BookStore.m:614` deleteBook; 204 on success, 404 if absent |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `src/BookStore.m:269` imports sqlite3; `kCreateTableSQL` creates `books` table; `-lsqlite3` in Makefile |
| R8 | JSON responses with appropriate HTTP status codes | ✓ implemented | `src/BookAPI.m:185` jsonResponseWithStatus; 201/200/204/400/404/405 all exercised |
| R9 | Input validation: title and author required | ✓ implemented | `src/BookStore.m:379-390` rejects missing/empty title/author with InvalidInput→400; TestStoreValidation |
| R10 | GET /health health-check | ✓ implemented | `src/BookAPI.m:60-65` returns `200 {status:"ok"}` |
| R11 | README with setup and run instructions | ✓ implemented | `README.md` (110 lines): Requirements, Build, Run, Test, curl examples |
| R12 | At least 3 unit/integration tests | ✓ implemented | `tests/RunTests.m`: 5 suites, 85 checks, test_coverage=1.0; no skips |

No prompt-factor requirements: `prompt=neutral` is the baseline "implement TASK.md" instruction, which adds no checkable instructions beyond TASK.md.

## Build & Test

Build and tests were **not re-run** — scores were read from `scores.json` (inline gate during `retort run`):

```text
scores.json: {"code_quality": 1.0, "test_coverage": 1.0, "defect_rate": 1.0,
              "maintainability": 0.706, "idiomatic": 0.82, "token_efficiency": 0.0147}
```

`test_coverage=1.0` ⇒ `make test` built and passed. Corroborated by the agent's own run log:

```text
make clean && make && make test → BUILD OK, 85 checks / 0 failures, exit 0
(_agent_stdout.log: "5 test suites, 85 checks" — store CRUD, store validation,
 author filtering, API routing/status codes, full integration over real TCP)
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source, src+tests) | 1651 |
| Files (source/docs, excl. logs & bin) | 13 |
| Dependencies | 0 third-party (system libsqlite3 + Foundation only) |
| Tests total (checks) | 85 |
| Tests effective | 85 |
| Skip ratio | 0% |
| Build | pass (from scores.json) |

## Findings

No correctness, build, test, or requirement findings. Top items (all info-level enhancements, full list in `findings.jsonl`):

1. [info] Thread-safe store — `NSLock` guards every DB op (`src/BookStore.m:336`)
2. [info] 201 Created returns a `Location` header (`src/BookAPI.m:139`)
3. [info] 405 Method Not Allowed with `Allow` header (`src/BookAPI.m:195`)
4. [info] Real-TCP integration test on an ephemeral port (`tests/RunTests.m` TestIntegrationOverHTTP)

## Reproduce

```bash
cd "experiments/adrianco/experiment-104-metaharness-mtp/rest-api-crud/runs/agent=hermes-local_effort=default_language=objc_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                 # stored build/test/lint scores (do NOT re-run)
cat ../../../REQUIREMENTS.json  # pinned R1–R12 checklist
# Optional, to re-verify locally (outside the archive):
#   make clean && make && make test   # expect: 85 checks / 0 failures, exit 0
```
