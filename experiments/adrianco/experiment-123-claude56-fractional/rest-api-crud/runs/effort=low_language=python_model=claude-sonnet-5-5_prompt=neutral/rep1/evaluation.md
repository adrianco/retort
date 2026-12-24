# Evaluation: effort=low_language=python_model=claude-sonnet-5-5_prompt=neutral · rep 1

## Summary

- **Factors:** language=python, model=claude-sonnet-5-5, effort=low, prompt=neutral (agent/framework=unknown)
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 5 passed / 0 failed / 0 skipped (5 effective) — from `test_coverage=0.96`
- **Build:** pass — not re-run (scores.json: `defect_rate=1.0`)
- **Lint:** pass — not re-run (scores.json: `code_quality=0.79`)
- **Architecture:** see `summary/index.md`
- **Findings:** 1 item in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 1 info)

The neutral prompt factor (`prompts/neutral.md`) prescribes no methodology and adds no checkable requirements beyond "include tests" (already R12), so there are no `P*` requirements.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `app.py:50-58` `create`; test `test_create_and_get` |
| R2 | GET /books lists all | ✓ implemented | `app.py:60-67` `list_books`; test `test_list_filter` |
| R3 | GET /books ?author= filter | ✓ implemented | `app.py:62-64`; test `test_list_filter` (`?author=B`) |
| R4 | GET /books/{id} by id (404 if absent) | ✓ implemented | `app.py:72-75` `get`; tests `test_create_and_get`, `test_update_delete` (404) |
| R5 | PUT /books/{id} updates | ✓ implemented | `app.py:77-87` `update`; test `test_update_delete` |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `app.py:89-95` `delete`; test `test_update_delete` (204 then 404) |
| R7 | Data stored in SQLite | ✓ implemented | `app.py:2,24-26` `sqlite3` + `CREATE TABLE books` |
| R8 | JSON responses + correct status codes | ✓ implemented | 201/200/404/400/204 across handlers; `jsonify` throughout |
| R9 | Validation: title & author required | ✓ implemented | `app.py:28-41` `validate`; test `test_validation` |
| R10 | GET /health endpoint | ✓ implemented | `app.py:46-48` `health`; test `test_health` |
| R11 | README with setup/run instructions | ✓ implemented | `README.md` (Setup / Run / Test sections) |
| R12 | ≥ 3 unit/integration tests | ✓ implemented | `test_app.py` 5 tests; `test_coverage=0.96` |

## Build & Test

Not re-run — stored scores read from `scores.json` (inline gate during `retort run`):

```text
scores.json: {"code_quality": 0.789, "token_efficiency": 0.023, "test_coverage": 0.96,
              "defect_rate": 1.0, "maintainability": 0.924, "idiomatic": 0.45}
```

`test_coverage=0.96` ⇒ build succeeded and all tests passed (96% line coverage). `defect_rate=1.0` ⇒ build+test succeeded. No skipped/xfail tests (`grep` of `test_app.py` = 0).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 147 (app.py 101 + test_app.py 46) |
| Files (excl. artifacts) | 9 (4 project: app.py, test_app.py, requirements.txt, README.md) |
| Dependencies | 2 (flask, pytest) |
| Tests total | 5 |
| Tests effective | 5 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

Top findings (full list in `findings.jsonl`):

1. [info] DELETE /books/{id} is not idempotent — `app.py:89-95` returns 404 on repeated delete (not required by spec).

No requirement gaps, build/test failures, or skipped tests.

## Reproduce

```bash
cd "experiments/adrianco/experiment-123-claude56-fractional/rest-api-crud/runs/effort=low_language=python_model=claude-sonnet-5-5_prompt=neutral/rep1"
cat scores.json                                   # stored build/test/lint scores
grep -cE "pytest\.skip|@pytest\.mark\.skip|xfail" test_app.py   # 0 skips
# optional, to re-verify: python -m venv venv && . venv/bin/activate && pip install -r requirements.txt && pytest
```
