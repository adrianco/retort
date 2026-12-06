# Evaluation: agent=hermes-local_language=erlang_model=mlxlocal/Qwen3.6-35B-A3B_prompt=neutral_stack=m35 · rep 1

*Second-opinion re-check of a prior evaluation (requirement_coverage 0.3333). Re-scored 2026-12-05.*

## Summary

- **Factors:** language=erlang, agent=hermes-local, model=mlxlocal/Qwen3.6-35B-A3B, prompt=neutral, stack=m35 (repair attempt; see FEEDBACK.md)
- **Status:** failed. The HTTP server never sends a response to any request.
- **Requirements:** 3/12 implemented, 4 partial (R2, R4, R6, R9), 5 missing (R1, R3, R5, R8, R10)
- **Tests:** passed (test_coverage=1.0, defect_rate=1.0 from scores.json); 9 fixture cases plus standalone `*_test/0` functions in `apps/book_api/test/book_api_test.erl`, 0 skipped. All of them test `book_db` only.
- **Build:** pass (implied by test_coverage=1.0)
- **Lint:** code_quality=1.0 (scores.json)
- **Architecture:** see `summary/index.md`
- **Findings:** 14 items in `findings.jsonl` (1 critical, 6 high, 4 medium, 3 low)

## Re-check of the first evaluator's claims

All five "not met" claims are **confirmed**. I looked for alternative implementations: there is no other HTTP server, no cowboy/elli dependency (rebar.config has only jsx), and nothing sets the `query_string` env. The first evaluator also **understated** the failure:

- **New, root cause:** `book_server.erl:44` puts the accepted socket in `{active, once}`, then `handle_client` calls `gen_tcp:recv` (`:54`). On an active socket that returns `{error, einval}` (reproduced in `erl` on an ephemeral port: `server recv -> {error,einval}`). `:65` swallows the error and `:68` closes the socket. **No request is ever parsed, so no route ever responds**, including the 400, 404 and 204 paths the first evaluator believed worked.
- **R10 / R8 confirmed:** `format_headers/2` (`:355`) puts charlists into a binary as default integer segments → badarg (reproduced: `{badarg, ... cause => {1,integer,type,"content-type"}}`). This would kill every 200/201 response even if the read were fixed.
- **R1 confirmed:** `read_request_body/0` (`:315-318`) is a stub returning `{ok,<<>>}`.
- **R5 confirmed:** `book_db:update_book(Id, #{})` at `:185`.
- **R3 confirmed:** `get_qs_params/0` (`:290-295`) reads an app env key that nothing sets; `?author=` paths miss the `"/books"` clause.

So R6 (DELETE) and R9 (validation), which the first pass counted as met, drop to **partial**: their logic exists and is unit-tested in `book_db`, but no HTTP request can reach them.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates | ✗ missing | body stub `book_server.erl:315-318`; create can never succeed |
| R2 | GET /books lists | ~ partial | `book_db:get_all_books/0` + list_books_test; HTTP dead (`:54`, `:355`) |
| R3 | ?author= filter | ✗ missing | `get_qs_params/0` `:290-295` never fed; DB filter works (`book_db.erl:98`) |
| R4 | GET /books/{id} | ~ partial | `book_db:get_book/1` + tests; HTTP dead |
| R5 | PUT /books/{id} | ✗ missing | `:185` updates with `#{}` |
| R6 | DELETE /books/{id} | ~ partial | `book_db:delete_book/1` + tests; HTTP handler `:201-215` unreachable |
| R7 | SQLite / embedded DB | ✓ implemented | on-disk term file `book_db.erl:20,62-65` (persistent, not in-memory; weak, see finding) |
| R8 | JSON + status codes | ✗ missing | no response ever sent (`:44`/`:54` einval); 200/201 would badarg (`:355`) |
| R9 | title/author required | ~ partial | `validate_create/4` `:255`, `book_db.erl:68-79` + validation tests; unreachable over HTTP |
| R10 | GET /health | ✗ missing | route `:113-114` unreachable and would crash (`:355`) |
| R11 | README | ✓ implemented | `README.md` setup, run and curl examples |
| R12 | ≥3 tests | ✓ implemented | `book_api_test.erl`, 9 cases, test_coverage=1.0 |

**requirement_coverage = 3/12 = 0.25** (down from the first evaluation's 0.3333)

## Build & Test

Not re-run, per the skill. Stored scores in `scores.json`: test_coverage=1.0, code_quality=1.0, defect_rate=1.0, maintainability=0.608, idiomatic=0.3.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (apps/**/*.erl) | 715 |
| Source modules | 5 + 1 test module |
| Dependencies | 1 (jsx) |
| Tests total | 9 fixture cases (plus standalone `_test` functions) |
| Skip ratio | 0% |

## Findings

1. [critical] The HTTP layer never sends a response (einval on recv, badarg in format_headers, charlist error bodies)
2. [high] R10: /health unreachable
3. [high] R1: POST body is a stub
4. [high] R5: PUT passes an empty map
5. [high] R3: query string never parsed

## Reproduce

```bash
cd /tmp && erl -noshell -eval 'Acc = <<>>, K="content-type", V="application/json", io:format("~p~n",[catch <<Acc/binary, K, ": ", V, "\r\n">>]), halt().'
# active-once + recv -> {error,einval}: listen on port 0, accept, inet:setopts(S,[{active,once}]),
# keep the acceptor alive, then gen_tcp:recv(S,4096,2000) from a spawned process.
```
