# Evaluation: hermes-local · python · Muse-Glimmer-1.5-30B-medium · q4med · neutral · rep 1

## Summary

- **Factors:** language=python, agent=hermes-local, model=llamacpp/Muse-Glimmer-1.5-30B-medium, stack=q4med, prompt=neutral
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list from `REQUIREMENTS.json`)
- **Prompt factor (neutral):** satisfied — prescribes no methodology, only that tests demonstrate the implementation; 8 tests do.
- **Tests:** 8 passed / 0 failed / 0 skipped (8 effective) — from `scores.json` test_coverage=0.96 and agent stdout `8 passed`
- **Build:** pass — not re-run; stored `test_coverage=0.96`, `defect_rate=1.0` from `scores.json`
- **Lint:** pass — stored `code_quality=0.79` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 2 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 2 info — both enhancements)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `app.py:90` create_book, INSERT at :100, returns 201 |
| R2 | GET /books lists all | ✓ implemented | `app.py:111` list_books, SELECT ORDER BY id |
| R3 | GET /books ?author= filter | ✓ implemented | `app.py:116` case-insensitive LIKE; test_app.py:53 |
| R4 | GET /books/{id} by id | ✓ implemented | `app.py:127` get_book, 404 at :135; test_app.py:59 |
| R5 | PUT /books/{id} updates | ✓ implemented | `app.py:138` update_book; test_app.py:63 |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `app.py:165` delete_book, 204/404; test_app.py:77 |
| R7 | Data stored in SQLite | ✓ implemented | `app.py:7` sqlite3, SCHEMA at :11, INSERT/SELECT throughout |
| R8 | JSON responses + status codes | ✓ implemented | `jsonify` + 201/200/404/400/405 handlers `app.py:177-187` |
| R9 | Validation: title & author required | ✓ implemented | `app.py:47` validate_book; test_app.py:37 |
| R10 | GET /health | ✓ implemented | `app.py:86` health → `{"status":"ok"}`; test_app.py:22 |
| R11 | README with setup/run | ✓ implemented | `README.md` setup/run/test/endpoints documented |
| R12 | ≥3 unit/integration tests | ✓ implemented | `test_app.py` 8 tests, test_coverage=0.96 |

## Build & Test

Not re-run — stored mechanical scores used per skill policy (`scores.json`):

```text
test_coverage = 0.96   (build + all tests passed; coverage 96%)
defect_rate   = 1.0    (build+test succeeded)
code_quality  = 0.79
maintainability = 0.93
idiomatic     = 0.0    (scorer artifact — model=haiku returned 0.0 in .idiomatic_cache.json; not a code property)
```

Agent stdout (`_agent_stdout.log`) corroborates: `venv/bin/pytest -q → 8 passed`; live-server smoke test on port 5123 (health 200, create 201, filtered list correct, missing-author POST → 400).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source: app.py + test_app.py) | 284 |
| Files (source) | 4 (app.py, test_app.py, requirements.txt, README.md) |
| Dependencies | 2 (Flask, pytest) |
| Tests total | 8 |
| Tests effective | 8 |
| Skip ratio | 0% |
| test_coverage | 0.96 |

## Findings

No critical/high/medium/low findings. Two info-level enhancements beyond spec:

1. [info] E1 — PUT supports partial updates with merged-record validation (`app.py:138`)
2. [info] E2 — App-factory pattern with env-configurable DB path enables isolated test DBs (`app.py:80`)

## Reproduce

```bash
cd "experiments/adrianco/experiment-117-muse-rep2-effort/medium/runs/agent=hermes-local_language=python_model=llamacpp/Muse-Glimmer-1.5-30B-medium_prompt=neutral_stack=q4med/rep1"
cat scores.json                       # stored mechanical scores (no re-run)
cat _agent_stdout.log                 # agent's own build/test transcript
grep -cE "^def test_" test_app.py     # 8
grep -rE "pytest\.skip|xfail" . --include="*.py" | wc -l   # 0
```
