# Evaluation: agent=hermes-local language=elixir model=llamacpp/Qwen4-35B-A3B-mtp prompt=neutral stack=q4mtp · rep 1

## Summary

- **Factors:** language=elixir, agent=hermes-local, model=llamacpp/Qwen4-35B-A3B-mtp, prompt=neutral, stack=q4mtp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list `REQUIREMENTS.json`)
- **Tests:** 52 passed / 0 failed / 0 skipped (52 effective)
- **Build:** pass — from `test_coverage=1.0` in `scores.json`/`retort.db` (compile clean, `--warnings-as-errors`)
- **Lint:** pass — `code_quality=1.0`; `mix format --check-formatted` clean per agent log
- **Architecture:** `run-summary` skill unavailable in this harness — see module notes below
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info — all enhancements beyond spec)

## Requirements

Pinned checklist from `rest-api-crud/REQUIREMENTS.json` (constant 12 for every run of this task).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates (title, author, year, isbn) | ✓ implemented | `router.ex` `post "/books"` → `Books.create_book/1` (`books.ex`); 201 + Location |
| R2 | GET /books lists all | ✓ implemented | `router.ex` `get "/books"` → `Books.list_books/1`; `SELECT ... ORDER BY id` |
| R3 | GET /books ?author= filter | ✓ implemented | `books.ex` `list_query/1` LOWER(author) LIKE; tested case-insensitive + substring |
| R4 | GET /books/{id}, 404 if absent | ✓ implemented | `router.ex` `get "/books/:id"` → `get_book/1`; `{:error, :not_found}` → 404 |
| R5 | PUT /books/{id} updates | ✓ implemented | `router.ex` `put "/books/:id"` → `update_book/2` (partial merge + re-validate) |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `router.ex` `delete "/books/:id"` → `delete_book/1`; 204 |
| R7 | Data in SQLite / embedded DB | ✓ implemented | `repo.ex` Exqlite.Sqlite3 GenServer, `CREATE TABLE books`; file-backed DB |
| R8 | JSON responses + correct status codes | ✓ implemented | `send_json/3`; 201/200/204/400/404/500 across router; tested |
| R9 | Validation: title & author required | ✓ implemented | `books.ex` `required_string/4` (rejects nil/blank) → 400; tested |
| R10 | GET /health | ✓ implemented | `router.ex` `get "/health"` → `%{status: "ok"}` 200 |
| R11 | README with setup + run instructions | ✓ implemented | `README.md` — deps.get/compile/run, PORT/BOOKS_API_DB env, curl examples |
| R12 | ≥ 3 unit/integration tests | ✓ implemented | 52 tests across `books_test.exs` (25), `router_test.exs` (23), `api_test.exs` (4); `test_coverage=1.0` |

Prompt factor `neutral` ("no methodology prescribed; include tests that demonstrate the
implementation meets the requirements") adds no checkable requirement beyond R12 — satisfied.

## Build & Test

Not re-run — stored mechanical scores used per skill policy.

```text
scores.json: test_coverage=1.0  code_quality=1.0  defect_rate=1.0
             maintainability=0.886  idiomatic=0.9  token_efficiency=0.0
# test_coverage=1.0 ⇒ build + all tests passed; code_quality=1.0 ⇒ lint clean
```

```text
mix test  (per _agent_stdout.log, confirmed by test_coverage=1.0)
52/52 passed — 25 unit, 23 router (Plug.Test), 4 end-to-end (raw HTTP over :gen_tcp vs live Bandit)
0 failures, 0 skipped
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (lib + config) | 578 |
| Lines of code (test) | 740 |
| Source files (lib/test/config) | 10 |
| Dependencies | 4 (plug, bandit, exqlite, jason) |
| Tests total | 52 |
| Tests effective | 52 |
| Skip ratio | 0% |
| Build / test | pass (test_coverage=1.0) |

## Findings

Top findings (full list in `findings.jsonl`) — all info-level enhancements beyond spec, no defects:

1. [info] E1 — POST /books sets a RESTful `Location` header on 201
2. [info] E2 — `?author=` filter escapes LIKE wildcards (`%`/`_`) so they match literally
3. [info] E3 — PUT is a partial update that re-validates the merged record

No critical/high/medium/low findings: all 12 pinned requirements are implemented and
exercised by passing tests; no skipped or disabled tests.

## Reproduce

```bash
cd "experiments/adrianco/experiment-103-qwen4-mtp/rest-api-crud/runs/agent=hermes-local_language=elixir_model=llamacpp/Qwen4-35B-A3B-mtp_prompt=neutral_stack=q4mtp/rep1"
cat scores.json                                   # stored mechanical scores (no re-run)
cat ../../../REQUIREMENTS.json                    # pinned 12-requirement checklist
grep -rEn "@tag :skip|:skip" test/                # confirm 0 skips
grep -rE "^\s*test " test/ | wc -l                # 52 test macros
# optional full re-run (slow): mix deps.get && mix test
```
