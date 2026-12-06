# Evaluation: agent=hermes-local language=c model=llamacpp/Qwen4-35B-A3B prompt=neutral stack=q4cpp · rep 1

## Summary

- **Factors:** language=c, model=llamacpp/Qwen4-35B-A3B, agent=hermes-local, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list `REQUIREMENTS.json`, R1–R12)
- **Tests:** 17 test functions across 4 suites, 0 skipped (17 effective); agent-reported 173 checks / 0 failed. `test_coverage=1.0` ⇒ build + all tests passed.
- **Build:** pass (not re-run — `test_coverage=1.0`, `defect_rate=1.0` from `scores.json`)
- **Lint:** pass — `code_quality=1.0` from `scores.json` (agent built `-Wall -Wextra -Wpedantic`, zero warnings)
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 4 info — all enhancements beyond spec)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `src/app.c:361 handle_create` → `src/db.c:107 db_add`; `tests/test_app.c:test_create_and_get` |
| R2 | GET /books lists all books | ✓ implemented | `src/app.c:397 handle_list` → `db_list`; `tests/test_app.c:test_list_and_filter` |
| R3 | GET /books ?author= filter | ✓ implemented | `src/app.c:176 query_author` + `db_list(author)` (case-insensitive); `test_list_and_filter`, `test_http.c` |
| R4 | GET /books/{id} single book, 404 | ✓ implemented | `src/app.c:419 handle_get` (404 at :432); `test_create_and_get` |
| R5 | PUT /books/{id} updates | ✓ implemented | `src/app.c:439 handle_update` → `db_update`; `tests/test_app.c:test_update_and_delete` |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `src/app.c:466 handle_delete` (204/404); `test_update_and_delete` |
| R7 | Data in SQLite / embedded DB | ✓ implemented | `src/db.c:6 #include <sqlite3.h>`, schema at :15, parameterized CRUD; `test_persistence_across_reopen` |
| R8 | JSON responses + status codes | ✓ implemented | JSON builder throughout `app.c`; codes 200/201/204/400/404/405 (`app.c:357,392,480,366,432,507`) |
| R9 | Validation: title & author required | ✓ implemented | `src/app.c:242 validate_book` rejects missing/blank → 400; `tests/test_app.c:test_validation`, `test_http_validation_over_wire` |
| R10 | GET /health | ✓ implemented | `src/app.c:348 handle_health` → `{"status":"ok"}`; `test_health`, `test_http_health` |
| R11 | README with setup/run | ✓ implemented | `README.md` (4.2 KB): features, build (`make`), run (`./book-api`), endpoints |
| R12 | >= 3 unit/integration tests | ✓ implemented | 17 test functions, 4 suites; `test_coverage=1.0` (build+tests passed) |

No prompt-factor requirements: the `neutral` prompt (`prompts/neutral.md`) prescribes no methodology, so there are no `P*` items.

## Build & Test

Build and tests were **not re-run** — the inline scoring gate already executed them and stored results (per the skill's "do not re-run" rule).

```text
scores.json (inline gate, this run):
  test_coverage = 1.0   # build + all tests passed
  defect_rate   = 1.0   # build+test succeeded
  code_quality  = 1.0   # lint/quality
  maintainability = 0.595
  idiomatic     = 0.82
  token_efficiency = 0.0139
```

```text
Agent _agent_stdout.log (self-reported, consistent with gate):
  Clean build, zero warnings under -Wall -Wextra -Wpedantic
  make test: 173 checks, 0 failed, exit 0
  Live curl smoke test of every endpoint, incl. validation errors, author filter, 404s, 405s, 204 on delete
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (src `.c`/`.h` only) | 2312 |
| Lines (incl. tests) | 3245 |
| Source files (src + tests, excl. binary/logs) | 14 |
| Dependencies | 1 system lib (`libsqlite3`) + `pthread` |
| Tests total | 17 functions / 4 suites (agent-reported 173 checks) |
| Tests effective | 17 (0 skipped) |
| Skip ratio | 0% |
| Build duration | n/a (not re-run; gate pass) |

## Findings

All 4 findings are `info`-level enhancements (beyond spec, not deductions) — full list in `findings.jsonl`:

1. [info] 405 Method Not Allowed for known paths with wrong method (`app.c:507,521,545`)
2. [info] End-to-end HTTP test incl. concurrency over real sockets (`test_http.c:test_http_concurrent_requests`)
3. [info] `?author=` filter percent/plus-decodes the query value (`app.c:176`)
4. [info] Parameterized SQL + mutex-serialised DB access (`db.c:112,119`, `app.c:25`)

## Reproduce

```bash
cd "experiments/adrianco/experiment-100-qwen4-35b/rest-api-crud-llamacpp/runs/agent=hermes-local_language=c_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                                   # stored build/test/lint scores (do not re-run)
cat ../../../../REQUIREMENTS.json                 # pinned R1–R12 checklist
grep -rhoE "void test_[a-zA-Z0-9_]+" tests/*.c | sort -u   # 17 test functions
grep -rnE "SKIP|#if 0|DISABLED" tests/            # 0 skipped
# Optional full rebuild (NOT required for scoring): make && make test
```
