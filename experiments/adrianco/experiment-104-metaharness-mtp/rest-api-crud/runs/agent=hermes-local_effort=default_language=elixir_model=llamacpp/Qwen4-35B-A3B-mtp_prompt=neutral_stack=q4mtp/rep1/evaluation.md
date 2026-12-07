# Evaluation: elixir · llamacpp/Qwen4-35B-A3B-mtp · neutral/q4mtp · rep 1

## Summary

- **Factors:** language=elixir, agent=hermes-local, model=llamacpp/Qwen4-35B-A3B-mtp, prompt=neutral, stack=q4mtp, effort=default
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing
- **Tests:** 38 passed / 0 failed / 0 skipped (38 effective)
- **Build:** pass (test_coverage=1.0 from scores.json ⇒ build + all tests passed)
- **Lint:** pass (code_quality=1.0 from scores.json; agent reports warning-free compile)
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info)

Scores (from `scores.json`): code_quality=1.0, test_coverage=1.0, defect_rate=1.0, maintainability=0.896, idiomatic=0.70, token_efficiency=0.0. The prompt factor is `neutral` (no methodology prescribed, "include tests"); it adds no checkable instructions beyond R12, so there are no `P*` requirements.

## Requirements

Pinned checklist from `rest-api-crud/REQUIREMENTS.json` (constant denominator = 12).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `router.ex:30`, `books.ex:33` create_book/1; test `books_test.exs:39`, `http_test.exs:98` |
| R2 | GET /books lists all books | ✓ implemented | `router.ex:18`, `books.ex:17`; test `router_test.exs`, `http_test.exs:107` |
| R3 | GET /books supports ?author= filter | ✓ implemented | `router.ex:22-24`, `books.ex:20`, `repo.ex:85`; test `books_test.exs:114`, `http_test.exs:111` |
| R4 | GET /books/{id} returns one book (404 if absent) | ✓ implemented | `router.ex:41`, `books.ex:24`; test `http_test.exs:133` (404) |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `router.ex:54`, `books.ex:51` merge semantics; test `router_test.exs`, `books_test.exs` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `router.ex:68`, `books.ex:69`; test `http_test.exs:124` (204) |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `repo.ex` exqlite, `CREATE TABLE books` `repo.ex:59`; dep `mix.exs:{:exqlite}` |
| R8 | JSON responses with appropriate status codes | ✓ implemented | `router.ex:87` send_json; 201/200/204/400/404 across routes; tested |
| R9 | Validation: title and author required | ✓ implemented | `books.ex:34-35,73-80`; test `books_test.exs:58-72`, `http_test.exs:129` (400) |
| R10 | GET /health health check | ✓ implemented | `router.ex:14`; test `http_test.exs:85` |
| R11 | README.md with setup and run instructions | ✓ implemented | `README.md` (setup/run/env vars/test sections) |
| R12 | At least 3 unit/integration tests | ✓ implemented | 38 tests across 3 files; test_coverage=1.0 |

## Build & Test

Not re-run — stored scores used per skill (test_coverage=1.0, code_quality=1.0 from `scores.json`).

```text
# evidence from _agent_stdout.log
mix test → 38 passed, 0 failed (compile warning-free)
Live curl smoke: health 200, create 201, missing-title 400, list/filter 200,
get 200, PUT 200, DELETE 204, unknown-id/route 404
```

Skip scan: `grep -rnE "@tag :skip|:pending|exclude" test/` → 0 matches. `effective_tests = 38 passed + 0 failed = 38`.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (lib source) | 510 |
| Lines of code (tests) | 506 |
| Files (excl. _build/deps) | 23 |
| Dependencies | 4 (plug, bandit, exqlite, jason) |
| Tests total | 38 |
| Tests effective | 38 |
| Skip ratio | 0% |
| Tokens (total incl. aux) | 1,297,062 (22 API calls) |

## Findings

Top findings (full list in `findings.jsonl`) — all info-level enhancements, no deductions:

1. [info] End-to-end HTTP tests against a live Bandit server (`test/http_test.exs:85`)
2. [info] LIKE metacharacters escaped in `?author=` filter (`repo.ex:205`)
3. [info] Parameterized SQL + GenServer-serialized DB access (`repo.ex`)

## Reproduce

```bash
cd "experiments/adrianco/experiment-104-metaharness-mtp/rest-api-crud/runs/agent=hermes-local_effort=default_language=elixir_model=llamacpp/Qwen4-35B-A3B-mtp_prompt=neutral_stack=q4mtp/rep1"
cat scores.json                       # stored mechanical scores (no re-run)
cat ../../../REQUIREMENTS.json         # pinned 12-item checklist
grep -rhE "^\s*test \"" test/*.exs | wc -l   # 38
grep -rnE "@tag :skip|:pending|exclude" test/ # 0 skips
```
