# Evaluation: agent=hermes-local · python · Muse-Glimmer-1.5-30B · q4cpp · neutral · rep 1

## Summary

- **Factors:** language=python, agent=hermes-local, model=llamacpp/Muse-Glimmer-1.5-30B, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** build+tests passed (`test_coverage=0.97`), 0 skipped — 11 test functions, one parametrized with 8 cases (~18 effective cases)
- **Build:** pass (from `scores.json` `defect_rate=1.0`, not re-run)
- **Lint:** pass — `code_quality=0.6222` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info)

Scores read from `scores.json` (inline gate output; build/test/lint **not** re-run per the skill):
`test_coverage=0.97`, `defect_rate=1.0`, `code_quality=0.6222`, `maintainability=1.0`, `idiomatic=0.78`, `token_efficiency=0.0108`.

## Requirements

Checklist from the experiment's pinned `smoke/REQUIREMENTS.json` (constant denominator = 12).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `app.py:163 create_book` → `BookStore.create` (`app.py:90`) |
| R2 | GET /books lists all books | ✓ implemented | `app.py:173 list_books` → `store.list` |
| R3 | GET /books ?author= filter | ✓ implemented | `app.py:175` passes `author`; `app.py:106` `LOWER(author)=LOWER(?)` |
| R4 | GET /books/{id} single book | ✓ implemented | `app.py:177 get_book`, 404 at `app.py:182` |
| R5 | PUT /books/{id} updates | ✓ implemented | `app.py:185 update_book` → `store.update` (`app.py:121`) |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `app.py:199 delete_book` → `store.delete` (`app.py:131`) |
| R7 | Data stored in SQLite | ✓ implemented | `app.py:81 sqlite3.connect`, schema `app.py:14` |
| R8 | JSON responses + status codes | ✓ implemented | `jsonify` throughout; 201/200/404/400/204/405 codes |
| R9 | title & author required | ✓ implemented | `app.py:44-52 validate_book_payload`; test `test_app.py:53-68` |
| R10 | GET /health endpoint | ✓ implemented | `app.py:159 health` → `{"status": "ok"}` |
| R11 | README with setup/run | ✓ implemented | `README.md` (setup, run, endpoints, tests) |
| R12 | ≥ 3 unit/integration tests | ✓ implemented | `test_app.py` 11 test fns; `test_coverage=0.97` |

Prompt factor `neutral` (`prompts/neutral.md`) prescribes no methodology and asks for tests demonstrating the requirements — satisfied by `test_app.py` (subsumed by R12); no separate `P*` requirements.

## Build & Test

Not re-run — scores read from `scores.json` (inline gate), per the skill:

```text
defect_rate   = 1.0   # build + tests succeeded
test_coverage = 0.97  # tests executed and passed
code_quality  = 0.6222
```

Test suite (`test_app.py`): health, create (+optional fields), 8 parametrized validation cases, invalid JSON, get+404, list+case-insensitive author filter, update (+validation/404), delete (+idempotent 404), JSON 404 for unknown route. 0 skips / xfails.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source: app.py + test_app.py) | 358 |
| Files (total, incl. artifacts/logs) | 15 |
| Dependencies (requirements.txt) | 2 (Flask, pytest) |
| Tests total | 11 functions (~18 cases with parametrize) |
| Tests effective | ~18 (0 skipped) |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

Top items by severity (full list in `findings.jsonl`) — all info-level enhancements, no defects:

1. [info] Validation beyond spec — bool rejected as `year`, `isbn` type-checked (`app.py:54-68`)
2. [info] JSON error handlers for 404/405 on unknown routes/methods (`app.py:206-212`)
3. [info] Thread-safe `BookStore` (RLock) + `create_app(db_path)` factory enabling per-test temp DBs (`app.py:73-85`, `app.py:138`)

## Reproduce

```bash
cd "experiments/adrianco/experiment-116-muse-glimmer-15/smoke/runs/agent=hermes-local_language=python_model=llamacpp/Muse-Glimmer-1.5-30B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                              # build/test/lint scores (not re-run)
cat ../../../../REQUIREMENTS.json            # pinned 12-item checklist
grep -rE "pytest\.skip|@pytest\.mark\.skip|xfail" . --include="*.py" | wc -l   # 0 skips
# Optional re-verify (do NOT needed for scoring): pytest -q
```
