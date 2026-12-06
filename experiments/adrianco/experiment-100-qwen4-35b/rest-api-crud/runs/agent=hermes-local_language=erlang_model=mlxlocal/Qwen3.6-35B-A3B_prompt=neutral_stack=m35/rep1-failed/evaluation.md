# Evaluation: erlang · hermes-local · Qwen3.6-35B-A3B (stack m35) · rep 1

> **Second opinion.** This re-checks a prior evaluation that scored
> `requirement_coverage=0.25` and claimed the HTTP layer (R1–R10) was non-functional.
> **Verdict: the first evaluator was CORRECT.** I independently confirmed the HTTP
> layer is dead at runtime for two separate reasons (below). I refine the
> *characterization* — the route requirements are **partial**, not flatly missing,
> because the handler code and the underlying `book_db` CRUD operations exist and
> are tested — but the **score is unchanged at 0.25**, since a partial earns no
> full-implementation credit and no REST endpoint actually works.

## Summary

- **Factors:** language=erlang, model=mlxlocal/Qwen3.6-35B-A3B, agent=hermes-local, prompt=neutral, stack=m35
- **Status:** failed (REST/HTTP layer non-functional at runtime; only the DB layer, README, and tests are complete)
- **Requirements:** 3/12 implemented, 9 partial, 0 missing → **requirement_coverage = 0.25**
- **Tests:** 9 passed / 0 failed / 0 skipped (9 effective) — `test_coverage=1.0` from scores.json; **all tests exercise `book_db` directly, none exercise HTTP**
- **Build:** pass — `test_coverage=1.0` ⇒ clean compile + eunit green (not re-run)
- **Lint:** pass — `code_quality=1.0` from scores.json (`warnings_as_errors` compile is clean)
- **Architecture:** inline below (run-summary skill not invoked)
- **Findings:** 10 items in `findings.jsonl` (1 critical, 2 high, 6 medium, 1 low)

## Verification of the first evaluator's claim (R1–R10 HTTP)

I went looking for the implementation before accepting it was missing. I **found**
handler code for every route, so the honest label is *partial*, not *missing* — but I
**confirm** it is non-functional at runtime, via two independent bugs:

1. **Wrong Cowboy generation.** `book_http.erl:7` declares `-behaviour(cowboy_handler)`
   and `rebar.config:3`/`rebar.lock` pin **cowboy 2.12.0**, but the module is written in
   the Cowboy **1.x** shape: `init/2` + `handle/2` + `terminate/2`. In Cowboy 2.x the
   only handler entry point is `init/2`; `book_http:init/2` (line 13) returns
   `{ok, Ref, #{}}` **without ever calling `cowboy_req:reply`**. All routing/response
   logic lives in `handle/2` (line 16) and `dispatch/3` (lines 36–55), which **Cowboy 2.x
   never calls**. Every request therefore gets no useful response.
2. **Atom/string vs binary mismatch.** Even if `handle/2` ran, `dispatch/3` matches the
   atom `'GET'` and list paths (`"/health"`, `"/books"`, `"/books/" ++ IdStr`). In Cowboy
   2.x `cowboy_req:method/1` returns a **binary** (`<<"GET">>`) and `cowboy_req:path/1`
   returns a **binary** (`<<"/health">>`), so every request would fall through to the
   `404` catch-all at line 54.

Corroborating evidence the HTTP layer never worked: no HTTP test exists (the eunit suite
header literally says *"Tests the database module directly"*), and the agent left scratch
file `test_server.escript` that starts the app and issues a live `GET /health` — a probe
it would only write if the server wasn't responding. So the first evaluator's core claim
holds.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ~ partial | `book_http.erl:58` handler + `book_db:insert_book` tested (`book_api_test.erl:52`), but route dead; also reads query-string not body |
| R2 | GET /books lists all | ~ partial | `book_http.erl:81` + `book_db:get_all_books` tested (`:71`); route dead |
| R3 | GET /books ?author= filter | ~ partial | `book_db:get_all_books_by_author` tested (`:108`); route dead + filter branch buggy (`book_http.erl:83`) |
| R4 | GET /books/{id} (+404) | ~ partial | `book_http.erl:104` + `book_db:get_book`/not_found tested (`:63,:137`); route dead |
| R5 | PUT /books/{id} updates | ~ partial | `book_http.erl:121` + `book_db:update_book` tested (`:82`); route dead |
| R6 | DELETE /books/{id} | ~ partial | `book_http.erl:151` + `book_db:delete_book` tested (`:96,:142`); route dead |
| R7 | SQLite / embedded DB | ✓ implemented | `book_db.erl` persists to disk via `file:consult`/`file:write_file`; meets "not in-memory" — but a flat term file, not a real embedded DB (see R7-note) |
| R8 | JSON responses + status codes | ~ partial | `jsx:encode`/reply only in unreachable handlers (`book_http.erl:68,87,…`); nothing served over HTTP |
| R9 | Validation: title+author required | ~ partial | `book_db` rejects + tested (`:123,:130`); HTTP 400 path (`validate_create`, `book_http.erl:176`) dead |
| R10 | GET /health | ~ partial | `dispatch('GET',"/health",…)` at `book_http.erl:36`, unreachable + untested |
| R11 | README with setup/run | ✓ implemented | `README.md` documents compile/test/release/run + endpoint examples |
| R12 | ≥3 unit/integration tests | ✓ implemented | 9 eunit tests, 0 skips, `test_coverage=1.0` |

Fully implemented: **R7, R11, R12 (3)**. Partial: **R1–R6, R8, R9, R10 (9)**. Missing: **0**.

## Build & Test

Not re-run — stored mechanical scores used per skill:

```text
scores.json: {"code_quality": 1.0, "test_coverage": 1.0, "defect_rate": 1.0,
              "maintainability": 0.753, "idiomatic": 0.3, "token_efficiency": 0.0}
# test_coverage=1.0 ⇒ clean compile + all eunit tests green.
# NOTE: the 9 tests call book_db directly; the HTTP layer is never executed,
#       so a green test suite does NOT imply the REST API works.
```

## Architecture (inline)

OTP app `book_api`: `book_api_app` (application) → `book_api_sup` (starts a ranch/cowboy
listener on 8080 with a correct `cowboy_router` dispatch) → `book_http` (**broken** Cowboy
2.x handler) and `book_db` (flat-file CRUD store). The supervisor wiring and router are
correct; the single point of failure is the handler module's callback shape and term
matching.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (erl source+test) | 586 |
| Files (apps+config) | 8 |
| Dependencies | 2 (cowboy 2.12.0, jsx 3.1.0) |
| Tests total | 9 |
| Tests effective | 9 |
| Skip ratio | 0% |
| HTTP integration tests | 0 |

## Findings

Top 5 by severity (full list in `findings.jsonl`):

1. [critical] Entire HTTP/REST layer is non-functional at runtime (`book_http.erl:7,13,16,36`)
2. [high] JSON responses + status codes never served (R8)
3. [high] GET /health unreachable and untested (R10)
4. [medium] POST /books route dead; reads query-string not body (R1)
5. [medium] ?author= filter route dead + filter branch buggy (R3)

## Reproduce

```bash
cd experiments/adrianco/experiment-100-qwen4-35b/rest-api-crud/runs/agent=hermes-local_language=erlang_model=mlxlocal/Qwen3.6-35B-A3B_prompt=neutral_stack=m35/rep1
cat scores.json                                   # stored mechanical scores (not re-run)
sed -n '5,55p' apps/book_api/src/book_http.erl    # cowboy_handler + init/2 + dead handle/2/dispatch/3
grep -n "cowboy" rebar.config rebar.lock          # cowboy 2.12.0
sed -n '1,10p' apps/book_api/test/book_api_test.erl  # "Tests the database module directly"
head -5 apps/book_api/src/book_db.erl             # "simple JSON file store"
```
