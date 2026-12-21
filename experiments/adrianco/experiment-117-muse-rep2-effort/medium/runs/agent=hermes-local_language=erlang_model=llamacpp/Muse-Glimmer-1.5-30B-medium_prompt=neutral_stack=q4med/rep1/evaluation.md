# Evaluation: erlang · Muse-Glimmer-1.5-30B-medium · q4med · neutral · rep 1

## Summary

- **Factors:** language=erlang, agent=hermes-local, model=llamacpp/Muse-Glimmer-1.5-30B-medium, prompt=neutral, stack=q4med
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 7 passed / 0 failed / 0 skipped (7 effective) — from `test_coverage=1.0`
- **Build:** pass — from stored scores (not re-run)
- **Lint:** pass — `code_quality=1.0` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 4 info)

Scores read from `scores.json` (inline gate, not re-run): `test_coverage=1.0`, `code_quality=1.0`, `defect_rate=1.0`, `maintainability=0.811`, `idiomatic=0.6`, `token_efficiency=0.0`. `test_coverage=1.0` ⇒ build + all tests passed.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `books_handler.erl:33` → `books_store:create/1` (`books_store.erl:76`) |
| R2 | GET /books lists all | ✓ implemented | `books_handler.erl:26` → `books_store:list_all/0` (`books_store.erl:91`) |
| R3 | GET /books ?author= filter | ✓ implemented | `books_handler.erl:27,140` author_filter → `list_by_author/1` (`books_store.erl:96`), case-insensitive substring |
| R4 | GET /books/{id}, 404 if absent | ✓ implemented | `books_handler.erl:44` → `books_store:get/1`; `not_found/1` at :49 |
| R5 | PUT /books/{id} updates | ✓ implemented | `books_handler.erl:54` → `books_store:update/2` (`books_store.erl:104`), 404 if missing |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `books_handler.erl:70` → `books_store:delete/1`; 204 on success, 404 if missing |
| R7 | Embedded DB persistence | ✓ implemented | `books_store.erl:34-54` Mnesia disc_copies table (SQLite-equivalent) |
| R8 | JSON responses + status codes | ✓ implemented | `reply/3` `books_handler.erl:156` json:encode; 201/200/204/400/404/405/500 across routes |
| R9 | Validation: title & author required | ✓ implemented | `books_handler.erl:113-134` validate/1 rejects empty/missing with 400; `validation_test` |
| R10 | GET /health | ✓ implemented | `books_handler.erl:21-25` returns `{"status":"ok"}`; `health_test` |
| R11 | README with setup/run | ✓ implemented | `README.md` — prerequisites, run, endpoints, tests |
| R12 | ≥ 3 tests | ✓ implemented | `test/books_tests.erl` — 7 EUnit integration tests; `test_coverage=1.0` |

No prompt-factor requirements: `prompt=neutral` is a framing variant with no additional checkable instructions; the pinned `REQUIREMENTS.json` is the complete checklist.

## Build & Test

Not re-run — stored scores used per the skill (compiled/OTP toolchain; duplication avoided).

```text
scores.json: test_coverage=1.0  (build + all tests passed)
             code_quality=1.0   defect_rate=1.0
```

```text
EUnit (test/books_tests.erl): 7 integration tests, 0 failures, 0 skipped
  health, create_and_get, validation, list_and_author_filter, update, delete,
  not_found_and_invalid_json — each starts the real app on an ephemeral port
  with a temp Mnesia dir and drives the HTTP API via httpc.
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 354 (src) + 147 (test) = 501 |
| Files | 6 |
| Dependencies | 1 direct (cowboy 2.12.0); JSON via OTP built-in `json` |
| Tests total | 7 |
| Tests effective | 7 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

All 4 findings are info-level (no deductions); full list in `findings.jsonl`:

1. [info] Error handling beyond spec — 400/404/405/500 all returned as JSON
2. [info] Concurrency-safe store via single gen_server + Mnesia transactions
3. [info] POST to /books/{id} returns 404 rather than 405 (minor REST nicety, not required)
4. [info] `init/2` returns original Req after replying rather than post-body Req2 (harmless; tests pass)

## Reproduce

```bash
cd "experiments/adrianco/experiment-117-muse-rep2-effort/medium/runs/agent=hermes-local_language=erlang_model=llamacpp/Muse-Glimmer-1.5-30B-medium_prompt=neutral_stack=q4med/rep1"
cat scores.json                                   # stored mechanical scores (build+test gate)
cat ../../../../REQUIREMENTS.json                 # pinned 12-item checklist
grep -cE "_test\(Ctx\) ->" test/books_tests.erl   # 7 tests
grep -rniE "skip|xfail" test/ --include="*.erl"    # 0 skips
# Optional re-run of the test gate (builds too):
rebar3 eunit
```
