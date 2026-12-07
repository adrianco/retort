# Evaluation: agent=claude-code effort=low language=c model=claude-haiku-5-5 prompt=neutral stack=none · rep 1

## Summary

- **Factors:** language=c, model=claude-haiku-5-5, agent=claude-code, effort=low, prompt=neutral, stack=none
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing
- **Tests:** 15 test functions, all passing / 0 failed / 0 skipped (15 effective)
- **Build:** pass (test_coverage=1.0 from scores.json ⇒ build + tests succeeded)
- **Lint:** pass (code_quality=1.0 from scores.json; built with `-Wall -Wextra -Werror -Wpedantic`)
- **Architecture:** hand-rolled HTTP/1.1 server + JSON parser over SQLite; `run-summary` skill not invoked (not registered as a Skill-tool skill in this session) — see inline note below
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `src/api.c:123` `handle_create` → `book_insert` `src/book.c:169`; test `tests/test_api.c:45` asserts 201 + Location |
| R2 | GET /books lists all books | ✓ implemented | `src/api.c:92` `handle_list` → `book_list_all` `src/book.c:203`; test `tests/test_api.c:108` |
| R3 | GET /books ?author= filter | ✓ implemented | `src/api.c:93` reads `author` query; SQL `WHERE (?1 IS NULL OR author = ?1 COLLATE NOCASE)` `src/book.c:211`; test `tests/test_api.c:108` |
| R4 | GET /books/{id} single book, 404 if absent | ✓ implemented | `src/api.c:138` `book_find`; 404 branch `src/api.c:145`; test asserts 200 and 404 `tests/test_api.c:52-66` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `src/api.c:149` → `book_replace` `src/book.c:241`; test `tests/test_api.c:146` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `src/api.c:162` → `book_delete` `src/book.c:256` (204/404); test `tests/test_api.c:146` |
| R7 | Data stored in SQLite | ✓ implemented | `src/book.c:14-36` schema + `db_open`; prepared statements throughout `src/book.c` |
| R8 | JSON responses with appropriate HTTP codes | ✓ implemented | `set_json`/`api_error` `src/api.c:16-69`; codes 201/200/204/400/404/405/500 across `src/api.c`; tests assert codes |
| R9 | Validation: title and author required | ✓ implemented | `copy_required_text` rejects missing/blank/non-string `src/book.c:52-69`; test `tests/test_api.c:77` (11 bad bodies → 400) |
| R10 | GET /health endpoint | ✓ implemented | `src/api.c:192-205` returns `{"status":"ok"}`; test `tests/test_api.c:184` |
| R11 | README with setup and run instructions | ✓ implemented | `README.md` — requirements, `make`/`make test`/`make run`, env-var config table |
| R12 | At least 3 unit/integration tests | ✓ implemented | 15 test functions (6 in `tests/test_api.c`, 9 in `tests/test_unit.c`); test_coverage=1.0 |

No prompt-factor requirements: `prompt=neutral` prescribes no methodology (`prompts/neutral.md`), so the `P*` list is empty.

## Build & Test

Build/test were **not re-run** — mechanical scores were read from the archive's `scores.json`:

```text
scores.json: {"code_quality": 1.0, "token_efficiency": 0.0297, "test_coverage": 1.0,
              "defect_rate": 1.0, "maintainability": 0.6213, "idiomatic": 0.85}
```

- `test_coverage=1.0` ⇒ `make test` built the library + test binary (compiled with `-Werror -Wpedantic`) and all checks passed.
- `defect_rate=1.0` ⇒ build + test succeeded.
- `code_quality=1.0` ⇒ clean under the quality scorer.

Test structure (`tests/test_main.c` runs `run_unit_tests()` then `run_api_tests()`, exit non-zero on any failure):

```text
unit:  json_parse_object, json_rejects_malformed, json_unicode_escapes, json_depth_limit,
       json_write_string_escapes, query_get, parse_head_ok, parse_head_errors,
       parse_head_header_case_insensitive
api:   create_and_get, validation, list_and_author_filter, update_and_delete,
       routing_and_health, special_characters_roundtrip
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source: src + tests, .c/.h) | 1967 |
| Source modules (src/*.c) | 6 (strbuf, json, book, http, api, main) |
| Files (src + tests + scripts) | 16 |
| Dependencies | 1 (libsqlite3; HTTP + JSON hand-rolled) |
| Tests total | 15 functions |
| Tests effective | 15 (0 skipped) |
| Skip ratio | 0% |
| Build/test | pass (from scores.json) |

## Findings

All 3 findings are info-level (no deductions):

1. [info] Hand-rolled HTTP/1.1 server and JSON parser instead of a library — `src/http.c`, `src/json.c`
2. [info] Validation exceeds spec (year range, isbn type/length, blank rejection) — `src/book.c:52-128`
3. [info] Single-threaded, one request per connection — `src/main.c:1-7` (acceptable for the spec)

## Reproduce

```bash
cd "experiments/adrianco/experiment-102-metaharness-timebudget/rest-api-crud/runs/agent=claude-code_effort=low_language=c_model=claude-haiku-5-5_prompt=neutral_stack=none/rep1"
cat scores.json                              # mechanical scores (build/test/lint), not re-run
cat ../../../REQUIREMENTS.json               # pinned 12-requirement checklist
make test                                    # optional re-verify: builds + runs the test binary
grep -cE "static void test_" tests/*.c       # test-function count
```
