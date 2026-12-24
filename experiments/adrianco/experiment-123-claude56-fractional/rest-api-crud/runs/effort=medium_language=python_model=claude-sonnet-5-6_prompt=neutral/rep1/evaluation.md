# Evaluation: effort=medium language=python model=claude-sonnet-5-6 prompt=neutral · rep 1

## Summary

- **Factors:** language=python, model=claude-sonnet-5-6, effort=medium, prompt=neutral
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing
- **Tests:** 29 passed / 0 failed / 0 skipped (29 effective)
- **Build:** pass — stored `test_coverage=0.92`, `defect_rate=1.0` from retort.db/scores.json (not re-run)
- **Lint:** pass — stored `code_quality=0.79`; `maintainability=0.97`, `idiomatic=0.85`
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info)

Prompt factor `neutral` (`prompts/neutral.md`) prescribes no methodology and asks
for tests demonstrating the requirements — satisfied by the 29-case suite (R12).

## Requirements

Checklist is the pinned `rest-api-crud/REQUIREMENTS.json` (constant denominator = 12).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `app.py:164-166` → `BookStore.create` `app.py:53-58`; `test_crud_lifecycle` |
| R2 | GET /books lists all books | ✓ implemented | `app.py:167-168` → `BookStore.list` `app.py:60-65`; `test_list_and_author_filter` |
| R3 | GET /books ?author= filter | ✓ implemented | `app.py:167` parses `author`; `app.py:63-65` `WHERE author=? COLLATE NOCASE`; `test_list_and_author_filter:67` |
| R4 | GET /books/{id} single book | ✓ implemented | `app.py:181` → `BookStore.get` `app.py:67-69`, 404 at `app.py:182-183`; `test_not_found` |
| R5 | PUT /books/{id} updates | ✓ implemented | `app.py:174-175` → `BookStore.update` `app.py:71-76`; `test_crud_lifecycle:52-54` |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `app.py:176-178` → `BookStore.delete` `app.py:78-79`, 204; `test_crud_lifecycle:56-58` |
| R7 | Data stored in SQLite | ✓ implemented | `BookStore` `app.py:26-79` uses `sqlite3`; table DDL `app.py:31-39` |
| R8 | JSON responses + status codes | ✓ implemented | `_send_json` `app.py:218-228`; `HTTPStatus` 201/200/404/400/405/413/501/503 throughout |
| R9 | Validation: title+author required | ✓ implemented | `validate_book` `app.py:101-106`; `test_invalid_input_is_rejected` (14 cases) |
| R10 | GET /health endpoint | ✓ implemented | `app.py:153-160` with DB ping; `test_health` |
| R11 | README with setup/run | ✓ implemented | `README.md` — Setup/Run/Test/API sections |
| R12 | ≥3 unit/integration tests | ✓ implemented | `test_app.py` 9 functions / 29 cases; `test_coverage=0.92` |

No skipped or disabled tests (`grep` for `pytest.skip`/`xfail`/`@skip` = 0).

## Build & Test

Not re-run — stored scores used per skill (`defect_rate=1.0` ⇒ build+test green).
From the run's archived agent log (`_agent_stdout.log`), the agent's own `pytest`:

```text
python -m pytest
............................. [100%]
Name     Stmts   Miss  Cover
app.py     177     21    88%
29 passed in 14.85s
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 387 (app.py 260 + test_app.py 127) |
| Files (excl. artifacts) | 11 |
| Dependencies | 0 runtime (stdlib only); pytest for tests |
| Tests total | 29 |
| Tests effective | 29 |
| Skip ratio | 0% |
| Build/test | pass (test_coverage 0.92, 88% line coverage) |

## Findings

Top findings (full list in `findings.jsonl`) — all info-level, no defects:

1. [info] Defensive input handling well beyond the spec (surrogate/bool/range/body-size guards)
2. [info] Thread-safe SQLite via per-operation connections
3. [info] PUT is a whole-record replace, not a partial update (documented)

## Reproduce

```bash
cd "experiments/adrianco/experiment-123-claude56-fractional/rest-api-crud/runs/effort=medium_language=python_model=claude-sonnet-5-6_prompt=neutral/rep1"
cat scores.json            # stored mechanical scores (build/test not re-run)
python -m pytest           # 29 passed (requires pytest)
grep -rEn "pytest\.skip|xfail" . --include="*.py" | wc -l   # 0 skips
```
