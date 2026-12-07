# Evaluation: agent=claude-code effort=low language=elixir model=claude-haiku-5-5 prompt=neutral stack=none · rep 1

## Summary

- **Factors:** language=elixir, model=claude-haiku-5-5, agent=claude-code, effort=low, prompt=neutral, stack=none
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 17 passed / 0 failed / 0 skipped (17 effective) — from `test_coverage=1.0`
- **Build:** pass — not re-run (`test_coverage=1.0` in `scores.json` ⇒ build + all tests passed)
- **Lint:** pass — `code_quality=1.0` in `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 1 item in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 1 info)

Clean run. A small, idiomatic Elixir/Plug/Ecto-SQLite3 service implementing the full CRUD spec with centralized error handling, input validation, a health check, SQLite persistence, a README, and 17 green tests.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `router.ex:19 post "/books"` → `books.ex:9 create_book/1`; test `router_test.exs:35` |
| R2 | GET /books lists all | ✓ implemented | `router.ex:14 get "/books"` → `books.ex:19 list_books/1`; test `router_test.exs:59` |
| R3 | GET /books ?author= filter | ✓ implemented | `books.ex:58 maybe_filter_author/2` (case-insensitive); tests `router_test.exs:63`, `books_test.exs:53` |
| R4 | GET /books/{id}, 404 if absent | ✓ implemented | `router.ex:28 get "/books/:id"` → `books.ex:32 get_book/1` returns `:not_found`; test `router_test.exs:68` |
| R5 | PUT /books/{id} updates | ✓ implemented | `router.ex:35 put "/books/:id"` → `books.ex:43 update_book/2`; test `router_test.exs:76` |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `router.ex:44 delete "/books/:id"` → `books.ex:51 delete_book/1`, 204; test `router_test.exs:85` |
| R7 | Data stored in SQLite | ✓ implemented | `repo.ex:3 Ecto.Adapters.SQLite3`, dep `ecto_sqlite3` (`mix.exs:36`), migration `priv/repo/migrations/20261206000000_create_books.exs` |
| R8 | JSON responses + status codes | ✓ implemented | `router.ex:116 json/3` sets content-type; codes 201/200/204/404/422/409/400 across routes; test `router_test.exs:40` asserts JSON content-type |
| R9 | Validation: title & author required | ✓ implemented | `book.ex:30 validate_required([:title,:author])`; tests `books_test.exs:19`, `router_test.exs:46`. Note: rejected with **422**, not 400 (see finding R9) |
| R10 | GET /health | ✓ implemented | `router.ex:10 get "/health"` → 200 `{status: ok}`; test `router_test.exs:30` |
| R11 | README with setup/run | ✓ implemented | `README.md` — Setup (`mix setup`), Run (`mix run --no-halt`), Test, API table |
| R12 | ≥3 tests | ✓ implemented | 17 tests across 2 files; `test_coverage=1.0` |

## Build & Test

Build/test not re-run per skill (stored mechanical scores authoritative):

```text
scores.json: {"code_quality": 1.0, "token_efficiency": 0.0, "test_coverage": 1.0,
              "defect_rate": 1.0, "maintainability": 0.957, "idiomatic": 0.82}
```

`test_coverage=1.0` ⇒ `mix test` built the project and all 17 tests passed. `defect_rate=1.0` corroborates. No skipped/disabled tests (`grep` for `@tag :skip|:pending` → 0).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (lib, source only) | 244 |
| Lines of code (test) | 176 |
| Files (source) | 11 |
| Dependencies (mix.exs) | 4 (plug_cowboy, jason, ecto_sql, ecto_sqlite3) |
| Tests total | 17 |
| Tests effective | 17 |
| Skip ratio | 0% |
| Build/test | pass (stored) |

## Findings

Full list in `findings.jsonl`:

1. [info] R9 — missing title/author rejected with 422, not the 400 named in `REQUIREMENTS.json`'s verify hint. TASK.md only requires "appropriate HTTP status codes"; 422 is semantically correct and malformed JSON does return 400. Not a defect — flagged only for cross-run comparison.

## Reproduce

```bash
cd "experiments/adrianco/experiment-102-metaharness-timebudget/rest-api-crud/runs/agent=claude-code_effort=low_language=elixir_model=claude-haiku-5-5_prompt=neutral_stack=none/rep1"
cat scores.json                 # stored mechanical scores (build/test/lint)
grep -rEc '^\s*test "' test/     # test count (10 + 7 = 17)
grep -rEn '@tag :skip|:pending' test/ | wc -l   # skips = 0
# full build+test (optional, authoritative scores already stored):
# mix setup && mix test
```
