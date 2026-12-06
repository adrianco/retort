# Evaluation: agent=hermes-local language=elixir model=llamacpp/Qwen4-35B-A3B prompt=neutral stack=q4cpp · rep 1

## Summary

- **Factors:** language=elixir, model=llamacpp/Qwen4-35B-A3B, agent=hermes-local, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list `REQUIREMENTS.json`)
- **Tests:** 58 passed / 0 failed / 0 skipped (58 effective) — `test_coverage=1.0` from `scores.json`
- **Build:** pass (not re-run; `test_coverage=1.0` ⇒ build + all tests passed)
- **Lint:** pass — `code_quality=1.0` from `scores.json`
- **Architecture:** `run-summary` skill not available in this session (see Architecture note below)
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 4 info)

## Requirements

Pinned checklist from `rest-api-crud-llamacpp-wall120/REQUIREMENTS.json` (constant 12-item denominator).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `lib/book_api/router.ex` `post "/books"` → `Store.create_book/1`; `store.ex` INSERT binds all four fields; test "POST /books creates a book and returns 201" |
| R2 | GET /books lists all books | ✓ implemented | `router.ex` `get "/books"` → `Store.list_books/1`; test "GET /books lists every book" |
| R3 | GET /books ?author= filter | ✓ implemented | `router.ex` passes `conn.query_params["author"]`; `store.ex:list_query/1` builds escaped `LIKE`; test "GET /books?author= filters case-insensitively" |
| R4 | GET /books/{id} single book (404 if absent) | ✓ implemented | `router.ex` `get "/books/:id"`; `store.ex:fetch_book/2` returns `{:error, :not_found}`; tests for found + 404 + 400 non-integer |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `router.ex` `put "/books/:id"` → `Store.update_book/2` (partial update); tests "updates only fields sent", "404 for unknown" |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `router.ex` `delete "/books/:id"` → `Store.delete_book/1`, 204 on success; tests "removes the book and returns 204", "404 for unknown" |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `exqlite ~> 0.43` in `mix.exs`; `store.ex` opens `Exqlite.Sqlite3`, `CREATE TABLE books`, parameterized SQL |
| R8 | JSON responses + appropriate status codes | ✓ implemented | `router.ex:json/3` sets `application/json`; router returns 201/200/204/400/404/413/500/503; status-code assertions across `router_test.exs` |
| R9 | Validation: title and author required | ✓ implemented | `book.ex:validate/2` marks title/author required → 400 `{"errors": ...}`; tests "rejects a missing title/author", "rejects blank titles" |
| R10 | GET /health health check | ✓ implemented | `router.ex` `get "/health"` pings DB (`Store.ping`), 200 ok / 503 unavailable; test "GET /health returns 200" |
| R11 | README.md with setup/run instructions | ✓ implemented | `README.md` (4.9 KB): deps.get / compile / `mix run --no-halt`, config, endpoint docs |
| R12 | At least 3 unit/integration tests | ✓ implemented | 58 test blocks across 4 files incl. real-HTTP `server_test.exs`; `test_coverage=1.0` |

No prompt-factor (`P*`) requirements: the `neutral` prompt prescribes no methodology beyond "include tests", already covered by R12.

## Build & Test

Not re-run per the skill — mechanical scores were read from the archive's `scores.json`:

```text
scores.json: {"code_quality": 1.0, "token_efficiency": 0.0, "test_coverage": 1.0,
              "defect_rate": 1.0, "maintainability": 0.8233, "idiomatic": 0.85}
```

```text
# interpretation
test_coverage = 1.0  ⇒ mix compile + mix test built and all tests passed
defect_rate   = 1.0  ⇒ build + test succeeded
code_quality  = 1.0  ⇒ lint/quality clean
# test inventory (grep of test/**/*.exs): 58 `test` blocks, 0 skip markers
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (lib only) | 766 |
| Lines of code (lib + config + test) | 1493 |
| Files (excl. _build/deps/.git) | 26 |
| Dependencies | 4 (plug, bandit, jason, exqlite) |
| Tests total | 58 |
| Tests effective | 58 |
| Skip ratio | 0% |
| Agent API calls | 71 (+1 aux) |
| Agent tokens | 8.98M total (135.8K output) |

## Findings

Top findings (full list in `findings.jsonl` — all info-level, no deductions):

1. [info] Author filter is a case-insensitive substring match with escaped LIKE wildcards (exceeds R3)
2. [info] Validation collects all field errors at once and coerces digit-string years (exceeds R9)
3. [info] End-to-end test boots a real Bandit server over TCP sockets (stronger than R12)
4. [info] SQLite access serialized through a single GenServer-owned connection (robust R7)

No requirement, build, test, or skipped-test findings. This is a clean, fully conformant run.

## Architecture

`run-summary` skill is not available in this session, so `summary/` was not generated.
Structure, in brief: `BookApi.Application` (OTP supervisor: `Store` + `Bandit`) → `BookApi.Router`
(Plug.Router HTTP layer, JSON + status codes) → `BookApi.Store` (GenServer owning one SQLite
connection, all CRUD serialized) and `BookApi.Book` (schema + validation/casting). Test env
disables the server/store so `mix test` starts its own temp-DB store via `BookApi.StoreCase`.

## Reproduce

```bash
cd "experiments/adrianco/experiment-100-qwen4-35b/rest-api-crud-llamacpp-wall120/runs/agent=hermes-local_language=elixir_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                                   # mechanical scores (build/test/lint already run)
cat ../../../../REQUIREMENTS.json                 # pinned 12-item checklist
grep -rcE '^\s*test ' test --include='*.exs'      # test inventory: 58, 0 skips
# to actually build+test (NOT required for scoring): mix deps.get && mix test
```
