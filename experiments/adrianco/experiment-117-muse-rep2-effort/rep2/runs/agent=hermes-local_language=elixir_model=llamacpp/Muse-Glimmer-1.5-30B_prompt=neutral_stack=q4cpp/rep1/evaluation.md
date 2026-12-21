# Evaluation: elixir · Muse-Glimmer-1.5-30B · hermes-local · q4cpp · rep 1

## Summary

- **Factors:** language=elixir, model=llamacpp/Muse-Glimmer-1.5-30B, agent=hermes-local, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 16 passed / 0 failed / 0 skipped (16 effective) — `test_coverage=1.0` from `scores.json`
- **Build:** pass (not re-run; `test_coverage=1.0` ⇒ build + tests succeeded)
- **Lint:** pass — `code_quality=1.0` from `scores.json`; `mix format` verified per agent log
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info)

Other stored scores: `defect_rate=1.0`, `maintainability=0.907`, `idiomatic=0.8`, `token_efficiency=0.0`.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates (title, author, year, isbn) | ✓ implemented | `router.ex` `post "/books"` → `Books.create/1` → `Repo.insert/4`, returns 201 |
| R2 | GET /books lists all | ✓ implemented | `router.ex` `get "/books"` → `Books.list/1` → `Repo.all/0` |
| R3 | GET /books ?author= filter | ✓ implemented | `Books.list/1` → `Repo.by_author/1` (case-insensitive LIKE); `router_test.exs` "GET /books?author= filters" |
| R4 | GET /books/{id} single (404 if absent) | ✓ implemented | `router.ex` `get "/books/:id"` → `Books.get/1`, 404 on `:not_found` |
| R5 | PUT /books/{id} updates | ✓ implemented | `router.ex` `put "/books/:id"` → `Books.update/2` (preserves omitted fields) |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `router.ex` `delete "/books/:id"` → `Books.delete/1`, returns 204 |
| R7 | Data in SQLite / embedded DB | ✓ implemented | `repo.ex` uses `Exqlite.Sqlite3` with a `books` table; `mix.exs` dep `:exqlite` |
| R8 | JSON responses + proper status codes | ✓ implemented | `router.ex:send_json` sets `application/json`; 201/200/204/400/404/500 used |
| R9 | Validation: title & author required | ✓ implemented | `books.ex:required_string` rejects nil/blank; `books_test.exs` "create requires title and author" |
| R10 | GET /health | ✓ implemented | `router.ex` `get "/health"` → `200 {"status":"ok"}`; `router_test.exs` "GET /health" |
| R11 | README with setup/run instructions | ✓ implemented | `README.md` — Setup (`mix deps.get`), Run (`mix run --no-halt`), API, Tests |
| R12 | ≥3 unit/integration tests | ✓ implemented | 16 tests across 3 files; `test_coverage=1.0` |

No prompt-factor requirements (`prompt=neutral`).

## Build & Test

Build and tests were **not re-run** — the mechanical scorers already ran them during scoring and stored the results.

```text
scores.json: test_coverage=1.0  code_quality=1.0  defect_rate=1.0
# test_coverage=1.0 ⇒ `mix test` built the project and all tests passed
```

```text
mix test  (per _agent_stdout.log, confirmed by test_coverage=1.0)
16 tests, 0 failures, 0 skipped
#   books_test.exs: 8   router_test.exs: 7   http_test.exs: 1
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source + tests) | 769 |
| Files (lib/test/config) | 10 |
| Dependencies | 4 (plug, bandit, exqlite, jason) |
| Tests total | 16 |
| Tests effective | 16 |
| Skip ratio | 0% |
| Build duration | not re-run (gated) |
| Agent API calls / output tokens | 60 / 18,177 |

## Findings

Top findings (full list in `findings.jsonl`) — all info-level, no defects:

1. [info] Real-HTTP end-to-end test beyond the 3-test minimum (`test/http_test.exs`)
2. [info] LIKE author filter escapes `\ % _` wildcards (`repo.ex:escape_like`)
3. [info] `?author=` is a documented case-insensitive substring match, not exact

## Reproduce

```bash
cd "experiments/adrianco/experiment-117-muse-rep2-effort/rep2/runs/agent=hermes-local_language=elixir_model=llamacpp/Muse-Glimmer-1.5-30B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                 # stored mechanical scores (build/test/lint)
cat ../../../../../REQUIREMENTS.json   # pinned 12-requirement checklist
grep -rE "^\s*test " test/ | wc -l     # 16 tests
# To actually run (not required for eval): mix deps.get && mix test
```
