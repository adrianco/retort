# Evaluation: rest-api-crud · erlang / llamacpp-Qwen4-35B-A3B / q4cpp · rep 1

## Summary

- **Factors:** language=erlang, model=llamacpp/Qwen4-35B-A3B, agent=hermes-local, prompt=neutral, stack=q4cpp, effort=default
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing
- **Tests:** 46 passed / 0 failed / 0 skipped (46 effective)
- **Build:** pass — from `test_coverage=1.0` / `defect_rate=1.0` in scores.json (compiled with `warnings_as_errors`)
- **Lint:** pass — `code_quality=1.0` from scores.json
- **Architecture:** `run-summary` skill not available in this environment; structure summarized below from source.
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 4 info)

Mechanical scores read from `scores.json` (inline gate output; not re-run per skill guidance):
`code_quality=1.0`, `test_coverage=1.0`, `defect_rate=1.0`, `maintainability=0.881`, `idiomatic=0.0`, `token_efficiency=0.0`.
(`idiomatic`/`token_efficiency` are 0.0 because those scorers did not run for this local model — see `note-idiomatic`; not a code deduction.)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `src/books_collection_handler.erl:85` handle_create → `books_store:create_book/1`; test `create_book_test` |
| R2 | GET /books lists all books | ✓ implemented | `src/books_collection_handler.erl:70` handle_list → `books_store:all_books/0`; test `list_books_test` |
| R3 | GET /books ?author= filter | ✓ implemented | `src/books_collection_handler.erl:74` + `books_store:books_by_author/1` (case-insensitive substring); test `filter_books_by_author_test` |
| R4 | GET /books/{id} single book (404 if absent) | ✓ implemented | `src/books_item_handler.erl:212` handle_get; tests `create_book_test`(readback), `get_missing_book_test` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `src/books_item_handler.erl:223` handle_put (partial merge) → `books_store:update_book/2`; tests `update_book_test`, `update_book_partial_test` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `src/books_item_handler.erl:252` handle_delete → `books_store:delete_book/1` (204); test `delete_book_test` |
| R7 | Data in SQLite / embedded DB equivalent | ✓ implemented | `src/books_store.erl` uses Mnesia `disc_copies` (Erlang's embedded on-disk DB), schema+table bootstrap, survives restart |
| R8 | JSON responses with appropriate status codes | ✓ implemented | `src/books_http.erl:128` json_reply; 201/200/204/400/404/405/413 across handlers; verified across the HTTP test suite |
| R9 | Validation: title and author required | ✓ implemented | `src/books_json.erl:319` validate_create → `required_binary` (rejects missing/null/blank/non-string → 400); tests `create_book_requires_title_test`, `create_book_requires_author_test`, `create_book_rejects_blank_title_test` |
| R10 | GET /health endpoint | ✓ implemented | `src/health_handler.erl:832` → 200 `{"status":"ok"}`; test `health_check_test` |
| R11 | README.md with setup/run instructions | ✓ implemented | `README.md` — rebar3 compile/shell, app start, config, curl examples, design notes |
| R12 | At least 3 unit/integration tests | ✓ implemented | 46 eunit tests across `test/books_json_tests.erl` (26 unit) + `test/books_http_tests.erl` (20 integration); `test_coverage=1.0` |

Prompt factor `neutral` (prompts/neutral.md) prescribes no methodology and only asks that tests demonstrate the requirements — satisfied by R12. No additional checkable `P` instructions.

## Build & Test

Not re-run (per skill §2). Mechanical gates read from `scores.json`:

```text
test_coverage = 1.0   # rebar3 eunit: build + all 46 tests passed
defect_rate   = 1.0   # build + test succeeded
code_quality  = 1.0   # compiled clean under erl_opts [debug_info, warnings_as_errors]
```

Test inventory (grepped):
```text
test/books_json_tests.erl : 26 unit tests (pure JSON encode/decode/validate layer)
test/books_http_tests.erl : 20 integration tests ({setup, with} generator; real Cowboy
                            listener on ephemeral port + throwaway Mnesia dir, driven via httpc)
skips/ignores detected    : 0
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (src, incl. .app.src) | 853 |
| Lines of code (test) | 458 |
| Files (excl. _build/.git) | 26 |
| Dependencies (direct) | 1 (cowboy 2.21 → ranch, cowlib; mnesia/inets ship with OTP) |
| Tests total | 46 |
| Tests effective | 46 |
| Skip ratio | 0% |
| Agent API calls / output tokens | 104 / 146,942 |

## Architecture (source-derived; run-summary unavailable)

`books_app` (application) → `books_sup` (one_for_all) → `books_listener` (gen_server owning the
Cowboy listener and a dense-ID ETS counter). Storage in `books_store` (Mnesia CRUD with a custom
set-dir→create-schema→start→create-table bootstrap and `wait_for_tables`). Pure
encode/decode/validation isolated in `books_json`. Shared HTTP plumbing in `books_http`. Three
`cowboy_handler` modules: `books_collection_handler` (/books), `books_item_handler` (/books/:id),
`health_handler` (/health).

## Findings

All findings are info-level (no correctness defects). Full list in `findings.jsonl`:

1. [info] enh-1 — Data-loss ID-counter resync bug found and fixed during self-verification (`mnesia:wait_for_tables`, fail-loud counter).
2. [info] enh-2 — 405 Method Not Allowed with RFC-9110 `Allow` header on both routes (beyond spec).
3. [info] enh-3 — Request body size cap → 413 and partial-read loop (beyond-spec hardening).
4. [info] note-idiomatic — `idiomatic`/`token_efficiency` are 0.0 only because those scorers did not run for this local model; not a code deduction (`code_quality=1.0`).

## Reproduce

```bash
cd "experiments/adrianco/experiment-101-metaharness-loop2/rest-api-crud/runs/agent=hermes-local_effort=default_language=erlang_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                                   # read stored mechanical gates (do NOT re-run)
grep -rhoE '^[a-z_]+_test(_)?\(' test/*.erl | wc -l   # 47 test-fn defs (46 run via generators)
grep -rnE 'skip|_test_skip' test/                 # 0 skips
# Build/test (only if verifying from scratch):
rebar3 eunit
```
