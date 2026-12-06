# Evaluation: rest-api-crud · agent=hermes-local model=Qwen4-35B-A3B-4bit stack=q4 prompt=neutral · rep 1

## Summary

- **Factors:** language=python, agent=hermes-local, model=mlxlocal/mlx-community--Qwen4-35B-A3B-4bit-text, prompt=neutral, stack=q4
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing
- **Tests:** 26 passed / 0 failed / 0 skipped (26 effective)
- **Build:** pass — from `test_coverage=0.97` (scores.json; build+tests ran, agent log: "26 passed, 94% coverage")
- **Lint:** pass — `code_quality=0.7888` (scores.json)
- **Architecture:** `run-summary` skill unavailable in this environment; see inline note below
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 3 info)

## Requirements

Checklist is the pinned `REQUIREMENTS.json` (12 items), used verbatim.

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `app.py:162-178` create_book INSERTs all four fields; `tests/test_api.py:48` |
| R2 | GET /books lists all books | ✓ implemented | `app.py:137-148` list_books; `tests/test_api.py:109` |
| R3 | GET /books ?author= filter | ✓ implemented | `app.py:140-145` case-insensitive filter; `tests/test_api.py:119-133` |
| R4 | GET /books/{id} single book (404 if absent) | ✓ implemented | `app.py:150-160` returns book or 404; `tests/test_api.py:146,153` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `app.py:180-207` (partial updates); `tests/test_api.py:167` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `app.py:209-220` 204/404; `tests/test_api.py:209` |
| R7 | Data stored in SQLite | ✓ implemented | `app.py:24-43` schema + `_connect`; persists to `books.db` |
| R8 | JSON responses + correct status codes | ✓ implemented | 201/200/404/400/405/204 throughout; JSON error handlers `app.py:120-130` |
| R9 | Validation: title and author required | ✓ implemented | `app.py:69` require_title_and_author; `tests/test_api.py:63-73` |
| R10 | GET /health | ✓ implemented | `app.py:133-135` returns `{"status":"ok"}`; `tests/test_api.py:39` |
| R11 | README.md with setup and run instructions | ✓ implemented | `README.md` — setup, run, API reference, examples |
| R12 | >= 3 unit/integration tests | ✓ implemented | 26 tests in `tests/test_api.py`; test_coverage=0.97 |

## Build & Test

Not re-run — stored mechanical scores used per evaluate-run Step 2.

```text
scores.json
test_coverage = 0.97   (build + tests ran; 1.0 == all pass)
defect_rate   = 1.0    (build+test succeeded)
code_quality  = 0.7889
maintainability = 1.0
idiomatic     = 0.8
```

```text
agent-reported (_agent_stdout.log): pytest -> 26 passed, 94% coverage of app.py
skip scan: 0 skipped/xfail tests (grep over tests/)
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (app.py) | 229 |
| Lines of code (tests) | 242 |
| Files (source) | app.py, tests/test_api.py, README.md, requirements.txt, pytest.ini |
| Dependencies | 2 (Flask, pytest) |
| Tests total | 26 |
| Tests effective | 26 |
| Skip ratio | 0% |
| test_coverage (stored) | 0.97 |

## Architecture (inline — run-summary unavailable)

Single-module Flask app using the application-factory pattern (`create_app(db_path)`), backed by SQLite via a request-scoped connection in `flask.g` with a teardown that closes it. Schema is created idempotently (`CREATE TABLE IF NOT EXISTS`) on first use. Payload validation is centralized in `_parse_book_payload` (shared by POST and PUT, with a `require_title_and_author` flag). JSON error handlers cover 400/404/405. DB path is configurable via `BOOKS_DB`. Tests use Flask's test client against a temp-file SQLite DB per test (fixture isolation).

## Findings

Full list in `findings.jsonl` (no critical/high/medium):

1. [low] Non-integer book id returns 404 rather than 400 (`app.py:153-155`) — acceptable, well-tested
2. [info] PUT supports partial updates beyond spec (`app.py:197-204`)
3. [info] JSON error handlers for 400/404/405 beyond spec (`app.py:120-130`)
4. [info] run-summary skill not available; architecture described inline

## Reproduce

```bash
cd "experiments/adrianco/experiment-100-qwen4-35b/rest-api-crud/runs/agent=hermes-local_language=python_model=mlxlocal/mlx-community--Qwen4-35B-A3B-4bit-text_prompt=neutral_stack=q4/rep1"
cat scores.json                         # stored mechanical scores (no re-run)
grep -cE "^def test_" tests/test_api.py # 26
grep -rE "skip|xfail" tests/            # 0
# optional live verification:
pytest
```
