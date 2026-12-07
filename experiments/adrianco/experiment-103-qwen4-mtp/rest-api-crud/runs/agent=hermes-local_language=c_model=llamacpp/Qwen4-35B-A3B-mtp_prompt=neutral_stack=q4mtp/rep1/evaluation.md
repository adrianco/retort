# Evaluation: c · llamacpp/Qwen4-35B-A3B-mtp · neutral · q4mtp · rep 1

## Summary

- **Factors:** language=c, agent=hermes-local, model=llamacpp/Qwen4-35B-A3B-mtp, prompt=neutral, stack=q4mtp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing
- **Tests:** 23 passed / 0 failed / 0 skipped (23 effective)
- **Build:** pass — `test_coverage=1.0` in scores.json (build + all tests passed)
- **Lint:** pass — `code_quality=1.0` in scores.json; agent reports `-Wall -Wextra -Wpedantic` clean
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 4 info)

Scores read from `scores.json` (this run was evaluated inline as a gate; it is not present in `retort.db`, which holds no C runs for this task). Mechanical scores: `test_coverage=1.0`, `code_quality=1.0`, `defect_rate=1.0`, `maintainability=0.689`, `token_efficiency=0.011`, `idiomatic=0.0` (scorer artifact — see findings).

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `src/book_api.c:200 handle_create` → `src/store.c:119 store_create` (INSERT); test `test_create_and_get` |
| R2 | GET /books lists all books | ✓ implemented | `src/book_api.c:259 handle_list` → `src/store.c:176 store_list`; returns `{"count":n,"books":[...]}` |
| R3 | GET /books supports ?author= filter | ✓ implemented | `src/book_api.c:262 query_get("author")`; `src/store.c:181 WHERE LOWER(author)=LOWER(?)`; test `test_list_filter_by_author:313` |
| R4 | GET /books/{id} returns one book (404 if absent) | ✓ implemented | `src/book_api.c:290 handle_get`, `store_get` returns 0→404; test `test_get_unknown_and_bad_ids:376` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `src/book_api.c:306 handle_update` → `src/store.c:248 store_update` (full replace); test `test_update:408` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `src/book_api.c:356 handle_delete` → `src/store.c:280 store_delete`; test `test_delete:471` |
| R7 | Data stored in SQLite | ✓ implemented | `src/store.c:41 store_open` (sqlite3, WAL, FULLMUTEX, CREATE TABLE books); test `test_persistence_across_restart:606` |
| R8 | JSON responses with appropriate status codes | ✓ implemented | 201+Location (`book_api.c:254`), 200, 204 (`:367`), 400, 404, 405+Allow (`:457`); test `test_method_not_allowed:511` |
| R9 | Validation: title and author required | ✓ implemented | `src/book_api.c:120 require_string` + `str_is_blank`; blank/missing → 400; test `test_validate_missing_required:129`, `test_create_validation_over_http:269` |
| R10 | GET /health endpoint | ✓ implemented | `src/book_api.c:417` → `200 {"status":"ok"}`; test `test_health:208` |
| R11 | README with setup and run instructions | ✓ implemented | `README.md` (5.6KB): requirements, build, run, endpoints, curl examples |
| R12 | At least 3 unit/integration tests | ✓ implemented | 23 tests (6 in `tests/test_json.c`, 17 in `tests/test_book_api.c`); `test_coverage=1.0` |

No prompt-factor requirements (`prompt=neutral`; no `prompts/neutral.md` instructions beyond the base task).

## Build & Test

Build/test were **not re-run** — stored mechanical scores are authoritative per the evaluate-run skill.

```text
scores.json
test_coverage = 1.0   → build succeeded + all tests passed
code_quality  = 1.0   → lint/quality clean
defect_rate   = 1.0   → build+test succeeded
```

```text
make test  (agent-reported, _agent_stdout.log)
23/23 pass; clean build with -Wall -Wextra -Wpedantic (zero warnings)
```

Skip scan: `grep -nE "skip|disabled|TODO|#if 0" tests/*.c` → 0 matches. No skipped or disabled tests.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only, src/) | 2200 |
| Lines of code (tests, tests/) | 1177 |
| Files (src + tests) | 16 |
| Dependencies | 2 system libs (libsqlite3, libpthread); no third-party packages |
| Tests total | 23 |
| Tests effective | 23 |
| Skip ratio | 0% |
| Build duration | not re-run (scores from scores.json) |

## Findings

All 4 findings are informational (no defects):

1. [info] From-scratch HTTP/1.1 server and JSON codec (enhancement beyond spec)
2. [info] Integration tests boot the real server and verify persistence across restart (enhancement)
3. [info] PUT is a full replace, not a partial update (documented judgment call, not a defect)
4. [info] idiomatic score cached as 0.0 (scorer artifact; code_quality=1.0)

## Reproduce

```bash
cd "experiments/adrianco/experiment-103-qwen4-mtp/rest-api-crud/runs/agent=hermes-local_language=c_model=llamacpp/Qwen4-35B-A3B-mtp_prompt=neutral_stack=q4mtp/rep1"
cat scores.json                                   # mechanical scores (authoritative)
grep -nE "skip|disabled|#if 0" tests/*.c          # skip scan: 0
grep -c "RUN_TEST" tests/test_json.c tests/test_book_api.c  # 23 tests
# (build/test deliberately not re-run — see evaluate-run skill step 2)
```
