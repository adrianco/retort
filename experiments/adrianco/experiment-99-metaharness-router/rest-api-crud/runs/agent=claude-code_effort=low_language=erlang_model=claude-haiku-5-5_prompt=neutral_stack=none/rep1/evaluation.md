# Evaluation: rest-api-crud · agent=claude-code effort=low language=erlang model=claude-haiku-5-5 prompt=neutral stack=none · rep 1

## Summary

- **Factors:** language=erlang, model=claude-haiku-5-5, agent=claude-code, effort=low, prompt=neutral, stack=none, framework=unknown
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list `REQUIREMENTS.json`, R1–R12)
- **Tests:** 9 passed / 0 failed / 0 skipped (9 effective) — from `test_coverage=1.0` in `scores.json`
- **Build:** pass (compiled with `warnings_as_errors`; `test_coverage=1.0` ⇒ build + all tests ran green)
- **Lint:** pass — `code_quality=1.0` from `scores.json`, 0 warnings (warnings-as-errors build succeeded)
- **Architecture:** `run-summary` skill not available in this environment — summary not generated. Module overview below.
- **Findings:** 2 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 2 info)

Stored scores (`scores.json`, used in lieu of re-running the toolchain):
`test_coverage=1.0`, `code_quality=1.0`, `defect_rate=1.0`, `maintainability=0.80`, `idiomatic=0.80`, `token_efficiency=0.0`.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `src/books_api.erl:12` POST → `books_store:create`; validated via `books_validate`; test `create_and_fetch`, `http_crud_roundtrip` |
| R2 | GET /books lists all books | ✓ implemented | `src/books_api.erl:17` → `books_store:list(undefined)`; test `list_filters_by_author` (asserts 3 returned) |
| R3 | GET /books supports ?author= filter | ✓ implemented | `src/books_api.erl:18` reads `author` query; `src/books_store.erl:90` `matches_author` (case-insensitive); test `list_filters_by_author`, `http_crud_roundtrip` (`?author=gibson`) |
| R4 | GET /books/{id} single by id (404 if absent) | ✓ implemented | `src/books_api.erl:23` fetch/`not_found`; test `create_and_fetch`, `bad_ids_and_routes` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `src/books_api.erl:30` → `books_store:update`; test `update_replaces_book` (incl. 404 on missing id) |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `src/books_api.erl:39` → `books_store:delete` returns 204; test `delete_removes_book` |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `src/books_store.erl:28` `dets:open_file` — OTP's on-disk embedded term store (documented in README as the embedded DB); not in-memory only |
| R8 | JSON responses + appropriate HTTP codes | ✓ implemented | `src/books_http.erl:150-156` sets `Content-Type: application/json`, `json:encode`; codes 200/201/204/400/404/405/422 across `books_api.erl` |
| R9 | Validation: title and author required | ✓ implemented | `src/books_validate.erl:33` `required_string` for title+author; test `create_rejects_missing_title_and_author` (asserts both fields flagged). Returns 422 (see info finding) |
| R10 | GET /health health check | ✓ implemented | `src/books_api.erl:10` → `{200, #{status => <<"ok">>}}`; test `http_health_check` |
| R11 | README.md with setup/run instructions | ✓ implemented | `README.md` — build/test/run commands, OTP version, config, endpoint docs |
| R12 | At least 3 unit/integration tests | ✓ implemented | `test/books_api_tests.erl` — 9 eunit tests (direct `books_api:handle` + live `httpc` round-trips); `test_coverage=1.0` |

**Prompt factor (`prompt=neutral`):** `prompts/neutral.md` prescribes no methodology and only asks for tests demonstrating the requirements (covered by R12). No additional checkable `P*` instructions.

## Build & Test

Not re-run — stored scores used per skill policy (`scores.json` present; re-running OTP compile/eunit would be pure duplication).

```text
rebar3 compile    # erl_opts: [debug_info, warnings_as_errors]
=> build pass (code_quality=1.0, 0 warnings; test_coverage=1.0 requires a clean build)

rebar3 eunit      # eunit_opts: [verbose]
=> 9 tests, all passing (test_coverage=1.0, defect_rate=1.0); 0 failed, 0 skipped
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only, `src/*.erl`) | 448 |
| Lines of code (tests, `test/*.erl`) | 149 |
| Files (excl. _build/.git) | 19 (incl. run artifacts, README, rebar config) |
| Dependencies (external) | 0 (pure OTP: kernel, stdlib, inets for tests) |
| Tests total | 9 |
| Tests effective | 9 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run; stored scores) |

## Module overview (run-summary unavailable)

- `books_app` / `books_sup` — OTP application + one_for_one supervisor over the store and HTTP listener.
- `books_http` — hand-rolled HTTP/1.1 transport on `gen_tcp` (`{packet, http_bin}`), one process per connection; parses target/query/body and delegates to `books_api:handle/4`.
- `books_api` — transport-independent routing; maps method+segments to `books_store` calls and returns `{Status, Payload}`.
- `books_store` — `gen_server` over a `dets` table; owns the auto-increment id counter and case-insensitive author filter.
- `books_validate` — payload validation (required title/author, optional year 0..9999, optional isbn).

## Findings

Full list in `findings.jsonl`. Both are informational (no correctness, build, or test defects):

1. [info] Validation failures return 422 rather than the 400 suggested by R9's `how_to_verify` — both are valid 4xx rejections; validation itself is fully implemented and tested.
2. [info] Hand-rolled HTTP transport on `gen_tcp` with zero external dependencies — a self-contained OTP service (beyond spec; framework=unknown).

## Reproduce

```bash
cd "experiments/adrianco/experiment-99-metaharness-router/rest-api-crud/runs/agent=claude-code_effort=low_language=erlang_model=claude-haiku-5-5_prompt=neutral_stack=none/rep1"
cat scores.json                       # stored mechanical scores (build/test/lint)
cat ../../REQUIREMENTS.json            # pinned R1–R12 checklist
wc -l src/*.erl test/*.erl            # LOC
grep -rinE "skip|disable|todo" test/ src/   # skip detection (none)
# Optional full re-run (not needed; scores.json authoritative):
#   rebar3 compile && rebar3 eunit
```
