# Evaluation: agent=claude-code effort=low language=erlang model=claude-haiku-5-5 prompt=neutral stack=none · rep 1

## Summary

- **Factors:** language=erlang, model=claude-haiku-5-5, agent=claude-code, effort=low, prompt=neutral, stack=none
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 16 passed / 0 failed / 0 skipped (16 effective) — EUnit, from `test_coverage=1.0`
- **Build:** pass (not re-run) — `test_coverage=1.0` in `scores.json` ⇒ `rebar3 eunit` built + passed
- **Lint:** pass — `code_quality=1.0` in `scores.json` (compiled with `warnings_as_errors`)
- **Architecture:** run-summary skill unavailable; module overview inline below
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `src/book_collection_handler.erl:23 create_book`, `book_store.erl:40 INSERT` |
| R2 | GET /books lists all | ✓ implemented | `book_collection_handler.erl:17 list_books`, `book_store.erl:55 SELECT ... ORDER BY id` |
| R3 | GET /books ?author= filter | ✓ implemented | `book_collection_handler.erl:18 proplists:get_value(<<"author">>...)`, `book_store.erl:58 WHERE author = ?1` |
| R4 | GET /books/{id} single (404 if absent) | ✓ implemented | `book_item_handler.erl:16 dispatch(<<"GET">>...)` → 200/404 |
| R5 | PUT /books/{id} updates | ✓ implemented | `book_item_handler.erl:19 dispatch(<<"PUT">>...)`, `book_store.erl:62 UPDATE` |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `book_item_handler.erl:35 dispatch(<<"DELETE">>...)` → 204/404 |
| R7 | Data in SQLite / embedded DB | ✓ implemented | `rebar.config` dep `esqlite`, `book_store.erl:35 esqlite3:open`, `migrate/1 CREATE TABLE books` |
| R8 | JSON responses + HTTP status codes | ✓ implemented | `book_json.erl:6 reply/3` sets content-type + `json:encode`; 201/200/204/400/404/405 across handlers |
| R9 | Validation: title & author required | ✓ implemented | `book_validate.erl:9 required_string` for title/author → 400 |
| R10 | GET /health | ✓ implemented | `book_health_handler.erl:8` → `{"status":"ok"}`; route `book_api_app.erl:22` |
| R11 | README with setup + run | ✓ implemented | `README.md` — Requirements/Setup/Run sections |
| R12 | ≥ 3 tests that run | ✓ implemented | 16 EUnit tests across 3 suites; `test_coverage=1.0` |

No requirement is partial or missing; no requirement scored on a stub.

## Build & Test

Build/test were **not re-run** — scores read from the archive's `scores.json`
(the eval ran inline as a gate during `retort run`):

```text
scores.json: {"code_quality": 1.0, "token_efficiency": 0.0, "test_coverage": 1.0,
              "defect_rate": 1.0, "maintainability": 0.9499, "idiomatic": 0.82}
```

- `test_coverage=1.0` ⇒ `rebar3 eunit` built the project (incl. the esqlite NIF, whose
  darwin link flags are patched in `rebar.config` overrides) and all tests passed.
- `code_quality=1.0` ⇒ clean compile under `erl_opts [debug_info, warnings_as_errors]`.
- `defect_rate=1.0` ⇒ build+test succeeded.

Test inventory (no skips — `grep -riE skip src test` → 0):

```text
test/book_api_tests.erl       7  end-to-end HTTP (health, CRUD flow, validation,
                                 malformed JSON 400, author filter, 404s, 405s)
test/book_store_tests.erl     3  store CRUD roundtrip, case-insensitive filter, not_found
test/book_validate_tests.erl  6  valid payload, optional nulls, missing fields,
                                 blank title, bad year, non-object body
                             ---
                              16 effective tests
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only, src/) | 350 |
| Lines of code (tests, test/) | 208 |
| Files (excl. _build/.git) | 25 |
| Dependencies (rebar.lock) | 2 direct (cowboy 2.12.0, esqlite 0.8.7) + transitive |
| Tests total | 16 |
| Tests effective | 16 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Architecture (inline — run-summary unavailable)

Clean OTP layering: `book_api_app` (application + Cowboy dispatch) → `book_api_sup`
→ `book_store` (a `gen_server` owning the single SQLite connection, serialising all
access). HTTP handlers are thin Cowboy handlers, one per resource
(`book_collection_handler` for `/books`, `book_item_handler` for `/books/:id`,
`book_health_handler` for `/health`). Cross-cutting concerns are factored out:
`book_json` (encode/decode + error envelope) and `book_validate` (payload
validation). Parameterised SQL throughout (no string interpolation). The route
table is shared between the app and the test fixture via `book_api_app:dispatch/0`.

## Findings

Top 5 by severity (full list in `findings.jsonl`) — all informational, no deductions:

1. [info] Case-insensitive author filter (`COLLATE NOCASE`) — enhancement beyond R3
2. [info] `Location` header on 201 Created — good REST hygiene beyond R8
3. [info] PUT uses full-replace validation (title+author required) — valid PUT semantics; R5 satisfied

## Reproduce

```bash
cd "experiments/adrianco/experiment-104-metaharness-mtp/rest-api-crud/runs/agent=claude-code_effort=low_language=erlang_model=claude-haiku-5-5_prompt=neutral_stack=none/rep1"
cat scores.json                       # stored mechanical scores (do not re-run build/test)
cat ../../../REQUIREMENTS.json        # pinned 12-item checklist
grep -riE "skip" src test | wc -l     # 0 skips
wc -l src/*.erl test/*.erl            # LOC
# optional, re-run the toolchain (slow; esqlite NIF needs a C compiler):
# rebar3 eunit
```
