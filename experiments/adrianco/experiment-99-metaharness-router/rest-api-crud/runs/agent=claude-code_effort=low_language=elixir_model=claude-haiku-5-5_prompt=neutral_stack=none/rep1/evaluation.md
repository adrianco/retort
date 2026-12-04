# Evaluation: rest-api-crud · agent=claude-code effort=low language=elixir model=claude-haiku-5-5 prompt=neutral stack=none · rep 1

## Summary

- **Factors:** language=elixir, model=claude-haiku-5-5, agent=claude-code, effort=low, prompt=neutral, stack=none
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 16 passed / 0 failed / 0 skipped (16 effective) — from `test_coverage=1.0`
- **Build:** pass (not re-run — `scores.json` `test_coverage=1.0` ⇒ build + all tests passed)
- **Lint:** pass — `code_quality=1.0` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 2 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 2 info)

Stored scores (`scores.json`, not re-run per skill step 2): `test_coverage=1.0`, `code_quality=1.0`, `defect_rate=1.0`, `maintainability=0.885`, `idiomatic=0.8`, `token_efficiency=0.0`.

## Requirements

Checklist is the pinned `rest-api-crud/REQUIREMENTS.json` (constant denominator = 12).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `router.ex:34` → `Book.build` + `Store.create`; `store.ex:66` INSERT of all four fields |
| R2 | GET /books lists all books | ✓ implemented | `router.ex:22`; `store.ex:78` `SELECT ... ORDER BY id` |
| R3 | GET /books supports `?author=` filter | ✓ implemented | `router.ex:25-29` builds `[author: ...]`; `store.ex:81` `WHERE author = ?1`; test `router_test.exs:66` |
| R4 | GET /books/{id} returns one book (404 if absent) | ✓ implemented | `router.ex:50`; `store.ex:145` `fetch_one` → `{:error, :not_found}` → `router.ex:55` 404 |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `router.ex:59`; `store.ex:92` atomic read-modify-write; test `router_test.exs:54` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `router.ex:79`; `store.ex:118` DELETE, 204 on success, 404 if absent |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `store.ex:8` `Exqlite.Sqlite3`; `store.ex:49` CREATE TABLE; dep `exqlite` in `mix.exs:26` |
| R8 | JSON responses with appropriate HTTP codes | ✓ implemented | `router.ex:110` `send_json`; codes 200/201/204/400/404/422/503 |
| R9 | Validation: title and author required | ✓ implemented | `book.ex:45-50` adds "is required"; `book.ex:58-65` rejects blank; 422 in `router.ex:46`; test `router_test.exs:78` |
| R10 | GET /health health-check | ✓ implemented | `router.ex:15-20` live DB probe via `Store.ping()`; test `router_test.exs:36` |
| R11 | README with setup and run instructions | ✓ implemented | `README.md` — Setup (`mix deps.get`), Run (`mix run --no-halt`), Test, config table |
| R12 | At least 3 unit/integration tests | ✓ implemented | 16 tests across `store_test.exs` (7) + `router_test.exs` (9); `test_coverage=1.0` |

No prompt-factor requirements: `prompt=neutral` and no per-level prompt file beyond the base instruction.

## Build & Test

Not re-run (skill step 2 — stored scores stand in for the toolchain):

```text
scores.json: test_coverage=1.0  ⇒ mix deps.get + mix test: build succeeded, all 16 tests passed
scores.json: code_quality=1.0   ⇒ lint/format clean
```

Skip detection (`@tag :skip` / `@moduletag :skip`): 0 occurrences across `test/`.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (lib, source only) | 393 |
| Lines of code (test) | 202 |
| Files (excl. _build/deps/.git) | 21 |
| Dependencies | 4 (plug, bandit, jason, exqlite) |
| Tests total | 16 |
| Tests effective | 16 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

Top findings (full list in `findings.jsonl`) — no defects; both are beyond-spec notes:

1. [info] Richer status-code vocabulary than spec requires (400 malformed / 422 validation / 503 DB down)
2. [info] /health performs a live DB probe (returns 503 when DB unreachable) rather than a static 200

## Reproduce

```bash
cd "experiments/adrianco/experiment-99-metaharness-router/rest-api-crud/runs/agent=claude-code_effort=low_language=elixir_model=claude-haiku-5-5_prompt=neutral_stack=none/rep1"
cat scores.json                                   # stored mechanical scores (build/test/lint)
cat ../../../REQUIREMENTS.json                    # pinned 12-requirement checklist
grep -rE '^\s*test "' test/ | wc -l               # 16 tests
grep -rE '@tag :skip|@moduletag :skip' test/ | wc -l   # 0 skips
# Optional full re-run (NOT needed — scores already stored):
#   mix deps.get && mix test
```
