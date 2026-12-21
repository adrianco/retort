# Evaluation: agent=hermes-local language=c model=Muse-Glimmer-1.5-30B-medium prompt=neutral stack=q4med · rep 1

## Summary

- **Factors:** language=c, model=llamacpp/Muse-Glimmer-1.5-30B-medium, agent=hermes-local, prompt=neutral, stack=q4med
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list from `REQUIREMENTS.json`)
- **Tests:** 10 passed / 0 failed / 0 skipped (10 effective) — from `test_coverage=1.0`
- **Build:** pass (test_coverage=1.0 ⇒ build + all tests passed; `scores.json`)
- **Lint:** pass — code_quality=1.0 (`scores.json`)
- **Architecture:** see `summary/index.md`
- **Findings:** 2 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 1 info)

Scores read from `{run_dir}/scores.json` (inline gate run — not yet in `retort.db`):
`test_coverage=1.0`, `code_quality=1.0`, `defect_rate=1.0`, `maintainability=0.416`,
`idiomatic=0.8`, `token_efficiency=0.0167`. Prompt factor `neutral` prescribes no
methodology, so there are no `P*` requirements.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `server.c:152 handle_create` → `db.c:47 db_create`; 201 at `server.c:174`; test_create_and_get |
| R2 | GET /books lists all | ✓ implemented | `server.c:178 handle_list` → `db.c:89 db_list`; test_list_and_author_filter |
| R3 | GET /books ?author= filter | ✓ implemented | `server.c:180 parse_query_param("author")` → `db.c:92` LIKE with wildcard escaping; test asserts filtered results |
| R4 | GET /books/{id} + 404 | ✓ implemented | `server.c:202 handle_get`; 404 at `server.c:205`; test_get_missing_404 |
| R5 | PUT /books/{id} updates | ✓ implemented | `server.c:212 handle_update` → `db.c:130 db_update`; partial update preserves fields; test_update |
| R6 | DELETE /books/{id} | ✓ implemented | `server.c:268 handle_delete` → `db.c:152 db_delete`; 204/404; test_delete |
| R7 | SQLite / embedded DB | ✓ implemented | `db.c:19 db_open` CREATE TABLE books; parameterized statements throughout |
| R8 | JSON + HTTP status codes | ✓ implemented | `server.c:22 send_response` (200/201/204/400/404/405/500); `Content-Type: application/json` |
| R9 | title & author required | ✓ implemented | `server.c:121 require_string` (present, string, non-blank) → 400; test_create_validation |
| R10 | GET /health | ✓ implemented | `server.c:355` returns `{"status":"ok"}`; test_health |
| R11 | README with setup/run | ✓ implemented | `README.md` — requirements, build (`make`), run, env vars, API table, examples |
| R12 | ≥3 tests | ✓ implemented | `tests/test_api.py` — 10 HTTP integration tests, 0 skipped; test_coverage=1.0 |

## Build & Test

Build and tests were **not re-run** — scores taken from `scores.json` (per the evaluate-run
skill: do not re-run the toolchain when stored scores exist).

```text
make            # (not re-run) — build inferred pass from test_coverage=1.0
```

```text
make test  →  python3 tests/test_api.py   # (not re-run)
test_coverage=1.0  ⇒  book-api built and all 10 integration tests passed
10 test functions, 0 skips (grep: 0 unittest.skip/xfail)
```

Tests are genuine HTTP integration tests: each starts the real `book-api` binary on a free
port against a temp SQLite DB and exercises health, full CRUD, validation (6 bad payloads +
malformed JSON), author filter (exact/partial/none), 404/405 handling, partial-update field
preservation, and persistence across a server restart.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (all source incl. tests) | ~1118 |
| Source files (c/h/py/Makefile/README) | 8 |
| Dependencies | 1 (SQLite3; JSON + HTTP hand-written) |
| Tests total | 10 |
| Tests effective | 10 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

Top findings (full list in `findings.jsonl`):

1. [low] Redundant second `db_get` in `handle_update` — `server.c:220-226` calls `db_get` a second time, discards the result, and always returns 404; a real DB error (`-1`) is masked as 404 Not Found. Harmless in practice (both calls agree) but dead/wasteful code.
2. [info] Serial single-connection server (`server.c:403-408`) — no concurrency; not required by the spec, noted for cross-run architecture comparison.

No critical, high, or medium findings. All 12 pinned requirements implemented; tests pass with no skips.

## Reproduce

```bash
cd "experiments/adrianco/experiment-117-muse-rep2-effort/medium/runs/agent=hermes-local_language=c_model=llamacpp/Muse-Glimmer-1.5-30B-medium_prompt=neutral_stack=q4med/rep1"
cat scores.json                                    # stored mechanical scores (authoritative; inline gate run)
cat ../../../../REQUIREMENTS.json                  # pinned 12-requirement checklist
grep -cE "def test_" tests/test_api.py             # 10 tests
grep -rE "unittest\.skip|pytest\.skip|xfail" tests/ | wc -l   # 0 skips
# Optional full re-run (NOT needed — scores.json already has results):
#   make && make test
```
