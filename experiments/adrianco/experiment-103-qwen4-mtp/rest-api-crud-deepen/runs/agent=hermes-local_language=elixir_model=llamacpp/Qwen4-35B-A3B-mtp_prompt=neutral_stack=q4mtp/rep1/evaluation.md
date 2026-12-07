# Evaluation: elixir · llamacpp/Qwen4-35B-A3B-mtp · q4mtp · neutral · rep 1

## Summary

- **Factors:** language=elixir, model=llamacpp/Qwen4-35B-A3B-mtp, agent=hermes-local, prompt=neutral, stack=q4mtp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 54 passed / 0 failed / 0 skipped (54 effective) — from `test_coverage=1.0`
- **Build:** pass — from `scores.json` `test_coverage=1.0` / `defect_rate=1.0` (not re-run)
- **Lint:** pass — `code_quality=1.0` from `scores.json`; agent reports `mix compile` clean, no warnings
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 4 info)

Scores read from `scores.json` (inline-gate archive): `code_quality=1.0`,
`test_coverage=1.0`, `defect_rate=1.0`, `maintainability=0.884`, `idiomatic=0.85`,
`token_efficiency=0.0`. Build/test/lint were **not** re-run, per the skill.

The `prompt=neutral` factor (`prompts/neutral.md`) prescribes no methodology and adds
no checkable requirement beyond "include tests" (covered by R12), so there are no `P*`
requirements.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `router.ex:44` → `books.ex:52` `create_book/1` → 201; `router_test.exs:59`, `http_test.exs:43` |
| R2 | GET /books lists all books | ✓ implemented | `router.ex:34` → `books.ex:27` `list_books/1`; `router_test.exs:109` |
| R3 | GET /books ?author= filter | ✓ implemented | `router.ex:35` passes `author`; `books.ex:108` `query_books/1` LIKE; `router_test.exs:122`, `books_test.exs:125` |
| R4 | GET /books/{id} single book (404 if absent) | ✓ implemented | `router.ex:63` → `books.ex:35` `get_book/1`; 404 at `router.ex:71`; `router_test.exs:143,150` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `router.ex:79` → `books.ex:74` `update_book/2`; `router_test.exs:164`, `books_test.exs:190` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `router.ex:105` → `books.ex:91` `delete_book/1` → 204; `router_test.exs:227` |
| R7 | Data in SQLite / embedded DB | ✓ implemented | `repo.ex` wraps `Exqlite.Sqlite3`; `mix.exs:26` `{:exqlite, "~> 0.43"}`; schema `repo.ex:12-20` |
| R8 | JSON responses + appropriate status codes | ✓ implemented | `router.ex:150` `send_json/3`; codes 201/200/204/400/404/413/500 across router; asserted throughout `router_test.exs` |
| R9 | Validation: title and author required | ✓ implemented | `books.ex:53-54` + `fetch_required_string/2` (`:154`) rejects missing/nil/blank/non-string → 400; `books_test.exs:65-88`, `router_test.exs:79-89` |
| R10 | GET /health health check | ✓ implemented | `router.ex:30` returns 200 `{"status":"ok"}`; `router_test.exs:50`, `http_test.exs:28` |
| R11 | README.md with setup and run instructions | ✓ implemented | `README.md` — Setup (`mix deps.get`/`mix compile`), Run (`mix run --no-halt`), endpoints, env config |
| R12 | At least 3 unit/integration tests | ✓ implemented | 54 tests across 3 files; `test_coverage=1.0` (all pass) |

## Build & Test

Not re-run — stored scores used per the skill (compiled-language re-runs are the slowest,
duplicative step). Evidence:

```text
scores.json: {"code_quality": 1.0, "test_coverage": 1.0, "defect_rate": 1.0,
              "maintainability": 0.8835, "idiomatic": 0.85, "token_efficiency": 0.0}
# test_coverage=1.0 ⇒ build + all tests passed; defect_rate=1.0 ⇒ build+test succeeded
```

```text
agent _agent_stdout.log (self-reported, consistent with scores):
  mix compile — clean, no warnings
  mix test    — 54/54 passed (unit + Plug.Test router + real-TCP end-to-end)
  live curl smoke on :8123 — health/create/validation/list/filter/get/put/delete/404 all correct
```

Test-layer breakdown (grep of `test/*.exs`): books_test 29, router_test 23, http_test 2 = 54.
Skipped/disabled tests: 0 (no `@tag :skip`, `.skip`, or `exclude`).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (lib, source only) | 562 |
| Files (excl. _build/deps/.git/harness files) | 17 |
| Dependencies (mix.exs) | 4 |
| Tests total | 54 |
| Tests effective | 54 |
| Skip ratio | 0% |
| Build duration | not re-run (gate-scored) |

## Findings

All 4 findings are informational (no deductions):

1. [info] End-to-end tests exercise a live Bandit server over real TCP (`http_test.exs`)
2. [info] LIKE wildcards in `?author=` filter escaped and matched literally (`books.ex:108-138`)
3. [info] PUT merge semantics distinguish omitted vs explicit null for year/isbn (`books.ex:186-193`)
4. [info] `token_efficiency=0.0` in scores.json — expected for a slow local MTP run, not a correctness issue

## Reproduce

```bash
cd "experiments/adrianco/experiment-103-qwen4-mtp/rest-api-crud-deepen/runs/agent=hermes-local_language=elixir_model=llamacpp/Qwen4-35B-A3B-mtp_prompt=neutral_stack=q4mtp/rep1"
cat scores.json                                   # stored mechanical scores (build/test/lint)
cat ../../../../REQUIREMENTS.json                 # pinned 12-requirement checklist
grep -rcE '^\s*test ' test/*.exs                  # 54 tests
grep -rnE '@tag :skip|\.skip|exclude' test/       # 0 skips
# Optional full re-run (slow, not required):
#   mix deps.get && mix test
```
