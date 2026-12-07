# Evaluation: agent=claude-code effort=low language=erlang model=claude-haiku-5-5 prompt=neutral stack=none · rep 1

## Summary

- **Factors:** language=erlang, model=claude-haiku-5-5, agent=claude-code, effort=low, prompt=neutral, stack=none
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** all passed / 0 failed / 0 skipped (`test_coverage=1.0` ⇒ build + all tests passed)
- **Build:** pass — from `scores.json` (`defect_rate=1.0`); not re-run
- **Lint:** pass — `code_quality=1.0` from `scores.json` (compiled with `warnings_as_errors`)
- **Architecture:** see `summary/index.md`
- **Findings:** 2 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 1 info)

Clean run. A well-structured Erlang/OTP + Cowboy + esqlite(SQLite) service that
implements every endpoint, persists to SQLite, validates input, and ships a
thorough EUnit suite (unit + full HTTP integration) plus a complete README.
`rebar.config` even carries a macOS-specific esqlite link-flag override so the
NIF links on recent toolchains.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `src/book_books_handler.erl:create` → `book_store:insert`, 201 + `Location`; integration `crud` test |
| R2 | GET /books lists all | ✓ implemented | `book_books_handler:list` → `book_store:list/1`; 200 JSON array |
| R3 | GET /books ?author= filter | ✓ implemented | `book_store:list_query` → `WHERE author = ? COLLATE NOCASE`; `author_filter` test |
| R4 | GET /books/{id} single (404 if absent) | ✓ implemented | `book_item_handler:dispatch(<<"GET">>...)` → `fetch`/`not_found` (404) |
| R5 | PUT /books/{id} updates | ✓ implemented | `dispatch(<<"PUT">>...)` → `book_store:update/2`, 200 / 404 on missing |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `dispatch(<<"DELETE">>...)` → `book_store:delete/1`, 204 / 404 |
| R7 | Data stored in SQLite | ✓ implemented | `src/book_store.erl` `esqlite3:open` + `CREATE TABLE books`; deps `esqlite` in `rebar.config` |
| R8 | JSON responses + appropriate codes | ✓ implemented | `book_http:reply_json`; codes 201/200/204/404/422/400/405/503 across handlers |
| R9 | title & author required | ✓ implemented | `src/book_validation.erl:text/2` rejects missing/blank; 422 returned (see finding — how_to_verify example cites 400) |
| R10 | GET /health | ✓ implemented | `src/book_health_handler.erl` pings DB, 200 / 503 |
| R11 | README with setup/run | ✓ implemented | `README.md` — requirements, setup, run, config, API table, examples, tests, layout |
| R12 | ≥3 unit/integration tests | ✓ implemented | 6 unit tests (`book_validation_tests`) + 5-case integration generator (`book_api_integration_tests`); `test_coverage=1.0` |

## Build & Test

Not re-run — stored mechanical scores used per skill policy:

```text
scores.json
{"code_quality": 1.0, "token_efficiency": 0.0, "test_coverage": 1.0,
 "defect_rate": 1.0, "maintainability": 0.828, "idiomatic": 0.7}
```

`test_coverage=1.0` ⇒ `rebar3 eunit` built the project and all tests passed.
`code_quality=1.0` with `warnings_as_errors` in `rebar.config` ⇒ clean compile.
No skipped/disabled tests found (`grep` for skip/ignore patterns → 0).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (src+test, .erl/.src) | 598 |
| Files (src+test) | 11 |
| Dependencies (rebar.config: cowboy, esqlite) | 2 direct (+5 transitive in rebar.lock) |
| Tests total | 6 unit + 5 integration cases (11) |
| Tests effective | 11 (0 skipped) |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

Other stored signals: `maintainability=0.828`, `idiomatic=0.7`,
`token_efficiency=0.0` (mechanical scorer artifacts, not re-derived here).

## Findings

Full list in `findings.jsonl`:

1. [low] R9 — validation failures return 422 while R9's `how_to_verify` example cites 400 (422 is a valid rejection code; requirement is satisfied).
2. [info] Validation/coverage beyond spec — ISBN-10/13 shape checks, length/year limits, 404-for-non-numeric-id and 405 method tests.

No critical, high, or medium findings.

## Reproduce

```bash
cd "experiments/adrianco/experiment-102-metaharness-timebudget/rest-api-crud/runs/agent=claude-code_effort=low_language=erlang_model=claude-haiku-5-5_prompt=neutral_stack=none/rep1"
cat scores.json                                   # stored build/test/lint signals
cat ../../REQUIREMENTS.json                        # pinned 12-item checklist
grep -rnE "\?_skip|skip\(|\{skip|@ignore" test/   # skipped-test scan (0)
# optional, re-run toolchain (slow; not required):
# rebar3 compile && rebar3 eunit
```
