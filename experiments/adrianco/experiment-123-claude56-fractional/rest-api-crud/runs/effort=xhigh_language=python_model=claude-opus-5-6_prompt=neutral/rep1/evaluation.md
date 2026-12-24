# Evaluation: effort=xhigh language=python model=claude-opus-5-6 prompt=neutral · rep 1

## Summary

- **Factors:** language=python, model=claude-opus-5-6, prompt=neutral, effort=xhigh (agent/framework=unknown in stack.json)
- **Status:** ok — all 12 pinned requirements implemented; one high-severity dependency defect in `requirements.txt` that is masked by the scorer's ambient environment
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 40 passed / 0 failed / 0 skipped (40 effective) — `test_coverage=1.0` from scores.json
- **Build:** pass (FastAPI app imports; `defect_rate=1.0` from scores.json) — not re-run
- **Lint:** pass — `code_quality=0.833` from scores.json
- **Architecture:** see `summary/index.md`
- **Findings:** 5 items in `findings.jsonl` (0 critical, 1 high, 0 medium, 0 low, 4 info)

Scores read from `scores.json` (inline gate; run not yet in `retort.db`):
`test_coverage=1.0`, `defect_rate=1.0`, `code_quality=0.833`, `maintainability=0.941`,
`idiomatic=0.93`, `token_efficiency=0.0236`.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates (title, author, year, isbn) | ✓ implemented | `main.py:55-59` `create_book` → `repository.py:53-60` `create` |
| R2 | GET /books lists all | ✓ implemented | `main.py:61-63` `list_books` → `repository.py:62-70` `find` |
| R3 | GET /books ?author= filter | ✓ implemented | `repository.py:62-70` casefold `instr` filter; `test_api.py:125-142` |
| R4 | GET /books/{id}, 404 if absent | ✓ implemented | `main.py:65-67` + `found()` `main.py:41-44`; `test_api.py:200-209` |
| R5 | PUT /books/{id} updates | ✓ implemented | `main.py:69-71` → `repository.py:79-88` `update`; `test_api.py:156-179` |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `main.py:73-76` → `repository.py:90-93` `delete`; `test_api.py:182-197` |
| R7 | Data stored in SQLite | ✓ implemented | `repository.py` sqlite3, AUTOINCREMENT schema; restart test `test_api.py:215-219` |
| R8 | JSON responses + correct codes | ✓ implemented | 201/200/204/404/422/503 across `main.py`; see DEP note (422 vs 400) |
| R9 | title & author required | ✓ implemented | `schemas.py:7-19` `RequiredText` min_length=1, strip; `test_api.py:70-90` |
| R10 | GET /health | ✓ implemented | `main.py:46-53` with DB ping + 503; `test_api.py:35-45` |
| R11 | README with setup & run | ✓ implemented | `README.md` setup/run/test/endpoints/examples |
| R12 | ≥3 unit/integration tests | ✓ implemented | `tests/test_api.py` 18 functions / 40 cases; `test_coverage=1.0` |

## Build & Test

Not re-run — stored scores used per the evaluate-run skill:

```text
scores.json: test_coverage=1.0  defect_rate=1.0  code_quality=0.833
=> build + all tests passed; lint clean enough for 0.833
```

Skip scan (grep): `pytest.skip|@pytest.mark.skip|xfail` = 0 matches in `tests/`.

**Caveat (see DEP-1):** `test_coverage=1.0` reflects the scorer's ambient
`httpx 0.28.1`. `requirements.txt` instead declares `httpx2` (a lookalike that
ships a `httpx2` module, not `httpx`), so a clean-room
`pip install -r requirements.txt && pytest` would fail collection with
`ModuleNotFoundError: No module named 'httpx'`.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 205 (books_api) + 219 (tests) = 424 |
| Files (source, excl. artifacts) | 5 (.py) |
| Dependencies | 4 declared (fastapi, uvicorn, pytest, httpx2) |
| Tests total | 40 (18 functions, parametrized) |
| Tests effective | 40 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

Top 5 by severity (full list in `findings.jsonl`):

1. [high] DEP-1 — `requirements.txt` declares lookalike `httpx2`, not the `httpx` that `TestClient` imports; clean-room install+test breaks (masked by ambient httpx).
2. [info] ENH-1 — Author filter is Unicode case-folding and SQL/LIKE-metacharacter-safe (`repository.py:37-38,66`).
3. [info] ENH-2 — `/health` does a real DB ping and returns 503 when storage is unusable (`main.py:46-53`).
4. [info] ENH-3 — Deleted ids not reused (AUTOINCREMENT) and persistence verified across restart (`test_api.py:194-219`).
5. [info] R8-note — Validation returns idiomatic 422 (not 400) with a JSON-safe detail list that survives NaN/surrogate bodies.

## Reproduce

```bash
cd "experiments/adrianco/experiment-123-claude56-fractional/rest-api-crud/runs/effort=xhigh_language=python_model=claude-opus-5-6_prompt=neutral/rep1"
cat scores.json                                   # stored build/test/lint scores
grep -rEn "pytest\.skip|@pytest\.mark\.skip|xfail" tests/ --include="*.py" | wc -l   # 0 skips
# DEP-1 verification (no execution of the wheel):
python3 -I -c "import urllib.request,json,zipfile,io; d=json.load(urllib.request.urlopen('https://pypi.org/pypi/httpx2/json')); w=next(u['url'] for u in d['urls'] if u['filename'].endswith('.whl')); z=zipfile.ZipFile(io.BytesIO(urllib.request.urlopen(w).read())); print(sorted({n.split('/')[0] for n in z.namelist()}))"
# To reproduce the clean-room failure: create a fresh venv WITHOUT httpx, pip install -r requirements.txt, pytest
```
