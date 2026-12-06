# Evaluation: hermes-local · objc · llamacpp/Qwen4-35B-A3B · neutral · q4cpp · rep 1

## Summary

- **Factors:** language=objc, agent=hermes-local, model=llamacpp/Qwen4-35B-A3B, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list in `../../REQUIREMENTS.json`)
- **Tests:** 14 passed / 0 failed / 0 skipped (14 effective)
- **Build:** pass — `test_coverage=1.0`, `defect_rate=1.0` from `scores.json`
- **Lint:** pass — `code_quality=1.0` from `scores.json` (Makefile compiles with `-Wall -Wextra`, no warnings per `_agent_stdout.log`)
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 4 info — all beyond-spec enhancements, no deductions)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `Sources/BookAPI.m:245 createBookFromBody:` → `BookStore.m:77 insertBookWithTitle:`; tested `Tests/BookAPITests.m:222` |
| R2 | GET /books lists all books | ✓ implemented | `Sources/BookAPI.m:230 listBooksWithQuery:` → `BookStore.m:176 allBooks`; tested `Tests/BookAPITests.m:248` |
| R3 | GET /books supports ?author= filter | ✓ implemented | `Sources/BookAPI.m:231-234`; `BookStore.m:181 booksByAuthor:` (case-insensitive exact); tested `Tests/BookAPITests.m:253,425` |
| R4 | GET /books/{id} returns one book (404 if absent) | ✓ implemented | `Sources/BookAPI.m:276 bookWithIdentifier:` returns 404 when nil; tested `Tests/BookAPITests.m:262,284` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `Sources/BookAPI.m:284 updateBook:body:` → `BookStore.m:117 updateBook:error:`; tested `Tests/BookAPITests.m:267` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `Sources/BookAPI.m:318 deleteBook:` → `BookStore.m:155 deleteBookWithIdentifier:` returns 204; tested `Tests/BookAPITests.m:279` |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `Sources/BookStore.m:22 sqlite3_open_v2`, schema `BookStore.m:31`; persistence-across-reopen test `Tests/BookAPITests.m:136` |
| R8 | JSON responses with appropriate status codes | ✓ implemented | `HTTPResponse JSONResponseWithObject:statusCode:`; 201/200/204/400/404/405 used throughout `BookAPI.m` |
| R9 | Validation: title and author required | ✓ implemented | `Sources/BookAPI.m:156 extractFieldsFromJSON:` rejects empty/blank title/author with 400; tested `Tests/BookAPITests.m:194` |
| R10 | GET /health endpoint | ✓ implemented | `Sources/BookAPI.m:56` returns `{"status":"ok"}` 200; tested `Tests/BookAPITests.m:184,379` |
| R11 | README.md with setup and run instructions | ✓ implemented | `README.md` — Requirements/Build/Run/Test/API sections with curl examples |
| R12 | At least 3 unit/integration tests | ✓ implemented | 14 test methods in 3 classes; `test_coverage=1.0` |

No prompt-factor requirements (`prompt=neutral`; no `prompts/neutral.md` instructions treated as checkable `P*` items beyond the base TASK.md).

## Build & Test

Build/test were **not re-run** — mechanical scores read from `scores.json` (inline gate output):

```text
scores.json: {"code_quality": 1.0, "token_efficiency": 0.0103, "test_coverage": 1.0,
              "defect_rate": 1.0, "maintainability": 0.6388, "idiomatic": 0.85}
```

Agent self-reported verification (`_agent_stdout.log`), consistent with the scores:

```text
make clean && make   — builds clean with -Wall -Wextra, no warnings
make test            — Executed 14 tests, with 0 failures (all three suites passed)
curl smoke test      — /health 200, POST 201+Location, 400 validation, list 200,
                       ?author filter 200, GET/PUT/DELETE 200/200/204, 404, 405, 400
```

`test_coverage=1.0` ⇒ build succeeded and all tests executed and passed.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source + tests) | 1890 |
| Source files (Sources/ + Tests/) | 10 |
| Workspace files (excl. build artifacts) | 22 |
| Dependencies | 0 external (Foundation + system libsqlite3) |
| Tests total | 14 |
| Tests effective | 14 |
| Skip ratio | 0% |
| API calls (agent) | 40 (+1 aux) |
| Tokens (total incl. aux) | 2,786,515 |

## Findings

No defects. Top items (all info-level enhancements beyond spec; full list in `findings.jsonl`):

1. [info] 405 Method Not Allowed with `Allow` header on known paths (`BookAPI.m:129`)
2. [info] 201 Created returns a `Location` header on POST /books (`BookAPI.m:270`)
3. [info] SQL fully parameterized; thread-safe serialized DB access (`BookStore.m`)
4. [info] End-to-end HTTP integration tests drive a real socket (`Tests/BookAPITests.m:314`)

## Reproduce

```bash
cd "experiments/adrianco/experiment-100-qwen4-35b/rest-api-crud-llamacpp-wall120/runs/agent=hermes-local_language=objc_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                                    # mechanical scores (do NOT re-run toolchain)
cat ../../REQUIREMENTS.json                         # pinned 12-requirement checklist
grep -rE "^\s*-\s*\(void\)test" Tests/*.m | wc -l   # 14 test methods
grep -rnE "XCTSkip|DISABLED_|\.skip" Tests/ | wc -l  # 0 skips
# Optional full rebuild (slow; scores already stored): make clean && make && make test
```
