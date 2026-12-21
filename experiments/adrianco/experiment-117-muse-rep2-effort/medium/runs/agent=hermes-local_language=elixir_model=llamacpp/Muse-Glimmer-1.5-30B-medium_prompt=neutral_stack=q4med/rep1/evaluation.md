# Evaluation: elixir · Muse-Glimmer-1.5-30B-medium · q4med · neutral · rep 1

## Summary

- **Factors:** language=elixir, agent=hermes-local, model=llamacpp/Muse-Glimmer-1.5-30B-medium, prompt=neutral, stack=q4med
- **Status:** ok (REPAIR run — prior attempt failed only because `deps/` was never fetched; `mix test` aborted before compiling)
- **Requirements:** 12/12 implemented, 0 partial, 0 missing
- **Tests:** 13 passed / 0 failed / 0 skipped (13 effective)
- **Build:** pass — from scores.json `test_coverage=1.0`, `defect_rate=1.0` (not re-run)
- **Lint:** pass — from scores.json `code_quality=1.0` (not re-run)
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 4 info)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `router.ex:13` → `books.ex:create/2` → `repo.ex:insert/2`; test `router_test.exs:35`, `http_test.exs:40` |
| R2 | GET /books lists all books | ✓ implemented | `router.ex:27` → `books.ex:list/1` → `repo.ex:all`; test `router_test.exs:64` |
| R3 | GET /books supports ?author= filter | ✓ implemented | `router.ex:28-37` fetch_query_params + `books.ex:list_by_author/2` → `repo.ex:80-88`; test `router_test.exs:58`, `books_test.exs:41` |
| R4 | GET /books/{id} returns a single book (404 if absent) | ✓ implemented | `router.ex:41-52`, `repo.ex:91-96` returns `:not_found`; test `router_test.exs:79` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `router.ex:54`, `books.ex:update/3`, `repo.ex:116`; test `router_test.exs:74`, `books_test.exs:53` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `router.ex:75` → `repo.ex:143`; test `router_test.exs:81`, `books_test.exs:66` |
| R7 | Data stored in SQLite/embedded DB | ✓ implemented | `repo.ex` uses Exqlite.Sqlite3, `CREATE TABLE books` (repo.ex:51-63), WAL mode; not in-memory |
| R8 | JSON responses with appropriate status codes | ✓ implemented | `send_json/3` (router.ex:117); 201/200/204/400/404 across routes |
| R9 | Validation: title and author required | ✓ implemented | `books.ex:check_required/3` (74-85) rejects nil/blank → 400; test `router_test.exs:48`, `books_test.exs:27` |
| R10 | GET /health health check | ✓ implemented | `router.ex:9` returns 200 `{"status":"ok"}`; test `router_test.exs:29`, `http_test.exs:37` |
| R11 | README with setup and run instructions | ✓ implemented | `README.md` — deps.get/compile/run, env vars, curl examples |
| R12 | At least 3 unit/integration tests | ✓ implemented | 13 tests across 3 files; `test_coverage=1.0` |

No `prompt`-factor requirements (prompt=neutral is a tone selector, not an added checklist).

## Build & Test

Not re-run — stored mechanical scores used per skill policy (`scores.json`).

```text
scores.json: {"code_quality": 1.0, "token_efficiency": 0.0, "test_coverage": 1.0,
              "defect_rate": 1.0, "maintainability": 0.8596, "idiomatic": 0.7}
```

```text
Agent stdout (_agent_stdout.log): mix deps.get + mix test → 13 passed
Root cause of prior failure: deps/ never fetched, so mix test aborted before compiling.
Agent also booted a real server and curl-verified every endpoint.
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (lib + config) | 461 |
| Lines of code (tests) | 220 |
| Files (source + tests + config + mix + README) | 12 |
| Dependencies | 4 (plug, bandit, exqlite, jason) |
| Tests total | 13 |
| Tests effective | 13 |
| Skip ratio | 0% |
| API calls / output tokens | 13 / 2746 |

## Findings

Top 5 by severity (full list in `findings.jsonl`) — all info-level enhancements, no deductions:

1. [info] Author filter escapes LIKE metacharacters (`%`, `_`) — `repo.ex:80-88`
2. [info] Repo serializes SQL through one GenServer for safe `last_insert_rowid` — `repo.ex:1-7`
3. [info] Real end-to-end HTTP test over raw sockets — `http_test.exs:36`
4. [info] PUT distinguishes omitted fields from explicit null — `books.ex:54-66`

## Reproduce

```bash
cd "experiments/adrianco/experiment-117-muse-rep2-effort/medium/runs/agent=hermes-local_language=elixir_model=llamacpp/Muse-Glimmer-1.5-30B-medium_prompt=neutral_stack=q4med/rep1"
cat scores.json                                  # stored mechanical scores (build/test/lint)
grep -rcE '^\s*test ' test/*.exs                 # test count = 13
grep -rnE '@tag :skip|@tag :pending' test/       # 0 skips
# Full build/test (optional, slow): mix deps.get && mix test
```
