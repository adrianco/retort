# Evaluation: q4-rec (python · hermes-local · Qwen4-35B-A3B-4bit) · rep 1

## Summary

- **Factors:** language=python, model=mlxlocal/mlx-community--Qwen4-35B-A3B-4bit-text, agent=hermes-local, prompt=neutral, stack=q4-rec
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`, 12 items)
- **Tests:** 12 passed / 0 failed / 0 skipped (12 effective)
- **Build:** pass (not re-run — `defect_rate=1.0` from `scores.json`)
- **Lint:** pass (not re-run — `code_quality=0.833` from `scores.json`)
- **Architecture:** see [`summary/index.md`](summary/index.md)
- **Findings:** 5 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 3 low, 2 info)

Scores read from `scores.json` (inline gate output): `test_coverage=0.75` (line coverage; tests executed and passed), `defect_rate=1.0` (build+test succeeded), `code_quality=0.833`, `maintainability=0.926`, `idiomatic=0.6`, `token_efficiency=0.0093`.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `app.py:72 create_book` INSERTs all four fields |
| R2 | GET /books lists all books | ✓ implemented | `app.py:41 get_books` SELECT * |
| R3 | GET /books supports ?author= filter | ✓ implemented | `app.py:47-50` filters by `author` query param |
| R4 | GET /books/{id} single book (404 if absent) | ✓ implemented | `app.py:58 get_book`, 404 at line 68 |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `app.py:102 update_book`, 404 if missing |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `app.py:140 delete_book`, returns 204 |
| R7 | Data stored in SQLite | ✓ implemented | `app.py:2,10-31` uses `sqlite3`, `books.db` table |
| R8 | JSON responses with correct status codes | ✓ implemented | `jsonify` + 200/201/204/400/404 throughout |
| R9 | Validation: title and author required | ✓ implemented | `app.py:78` returns 400 if keys missing (presence-only — see finding) |
| R10 | GET /health health check | ✓ implemented | `app.py:36 health_check` returns `{status: healthy}`, 200 |
| R11 | README.md with setup/run instructions | ✓ implemented | `README.md` "Setup and Running": venv, pip install, `python app.py` |
| R12 | At least 3 unit/integration tests | ✓ implemented | `test_app.py` 12 test functions, all pass (`defect_rate=1.0`) |

## Build & Test

Not re-run per the evaluate-run contract — stored mechanical scores were used.

```text
# source: scores.json (inline gate)
defect_rate   = 1.0    => build + tests succeeded
test_coverage = 0.75   => tests executed and passed; 75% line coverage
code_quality  = 0.833
```

```text
# tests: test_app.py (pytest, Flask test client)
12 collected, 12 passed, 0 failed, 0 skipped
agent stdout: "All 12 tests passing" (corroborated by defect_rate=1.0)
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only, non-blank) | 503 (app.py 130, test_app.py 245, verify.py 128) |
| Files (excl. caches/artifacts) | app.py, test_app.py, verify.py, README.md, requirements.txt |
| Dependencies | 1 (Flask==3.1.3) |
| Tests total | 12 |
| Tests effective | 12 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |
| Tokens (total incl. auxiliary) | 995,526 over 36 API calls (local, $0) |

## Findings

Top 5 by severity (full list in `findings.jsonl`):

1. [low] Validation checks key presence only, not empty strings — `app.py:78`
2. [low] `test_create_book_invalid_year` is a no-op that always passes — `test_app.py:255-271`
3. [low] Flask debug mode enabled in `__main__` — `app.py:162`
4. [info] `request.get_json()` may raise 415 on non-JSON bodies — `app.py:75,105`
5. [info] Adds created_at/updated_at timestamps beyond spec — `app.py:26-27`

No critical, high, or medium findings: the run fully implements the pinned spec and all tests pass.

## Reproduce

```bash
cd "experiments/adrianco/experiment-100-qwen4-35b/rest-api-crud-temp1/runs/agent=hermes-local_language=python_model=mlxlocal/mlx-community--Qwen4-35B-A3B-4bit-text_prompt=neutral_stack=q4-rec/rep1"
cat scores.json                       # stored mechanical scores (no re-run)
cat ../../../../REQUIREMENTS.json      # pinned 12-item checklist
grep -rcE "def test_" test_app.py      # 12 tests
grep -rE "pytest\.skip|@pytest\.mark\.skip|xfail|skipTest" . --include="*.py" | wc -l   # 0 skips
```
