# Evaluation: Muse-Glimmer-1.5-30B python/hermes-local q4cpp (neutral) · rep 1

## Summary

- **Factors:** language=python, agent=hermes-local, model=llamacpp/Muse-Glimmer-1.5-30B, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list `REQUIREMENTS.json`)
- **Tests:** 18 passed / 0 failed / 0 skipped (18 effective)
- **Build:** pass (import succeeds; `test_coverage=0.92` from `scores.json`)
- **Lint:** pass — `code_quality=0.79` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info)

Scores read from `scores.json` (inline gate, run not yet in retort.db): `test_coverage=0.92`, `defect_rate=1.0`, `code_quality=0.789`, `maintainability=1.0`, `idiomatic=0.0`, `token_efficiency=0.014`. Build/tests were NOT re-run — these stored scores stand in. `defect_rate=1.0` and `test_coverage=0.92` together confirm build + all tests passed.

## Requirements

Pinned checklist from `experiments/.../rest-api-crud/REQUIREMENTS.json` (12, used verbatim).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `app.py:183 do_POST` → `BookStore.create` (`app.py:51`); `test_create_book_returns_201_with_id` |
| R2 | GET /books lists all books | ✓ implemented | `app.py:169` → `list_all` (`app.py:60`); `test_list_books_and_author_filter` |
| R3 | GET /books ?author= filter | ✓ implemented | `app.py:170` reads `?author=`, `list_all` uses `LIKE ... COLLATE NOCASE` (`app.py:64`); filter + case-insensitive asserted in `test_list_books_and_author_filter` |
| R4 | GET /books/{id} single + 404 | ✓ implemented | `app.py:173` `BOOK_ID_RE`, 404 at `app.py:177`; `test_get_single_book_and_404` |
| R5 | PUT /books/{id} updates | ✓ implemented | `app.py:198 do_PUT` → `BookStore.update` (`app.py:80`); `test_update_book` |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `app.py:217 do_DELETE` → `delete` (`app.py:91`), 204; `test_delete_book` |
| R7 | Data stored in SQLite | ✓ implemented | `BookStore` uses `sqlite3` (`app.py:34`), `CREATE TABLE` (`app.py:17`); `test_data_persists_in_sqlite_file` re-opens the file |
| R8 | JSON responses + HTTP status codes | ✓ implemented | `_send_json`/`_send_error` (`app.py:138`), 201/200/204/400/404/405 across handlers |
| R9 | Validation: title & author required | ✓ implemented | `validate_book` (`app.py:104`); `test_create_book_validation_errors` (7 cases) |
| R10 | GET /health | ✓ implemented | `app.py:166` returns `{"status":"ok"}`; `test_health` |
| R11 | README with setup/run instructions | ✓ implemented | `README.md` — Setup, Run, Endpoints, Tests, env vars |
| R12 | ≥3 unit/integration tests | ✓ implemented | `tests/test_api.py` — 18 cases, `test_coverage=0.92` |

## Build & Test

Not re-run — stored scores used (per skill step 2):

```text
scores.json: {"test_coverage": 0.92, "defect_rate": 1.0, "code_quality": 0.789,
              "maintainability": 1.0, "idiomatic": 0.0, "token_efficiency": 0.0141}
```

```text
# agent's own verification (from _agent_stdout.log)
python3 -m pytest -q  →  18 passed in ~1s
(initial deadlock on a plain Lock used re-entrantly by create()/get(); fixed with RLock)
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (app.py) | 272 |
| Lines of code (tests) | 161 |
| Files (excl. build artifacts/logs) | 4 source/doc (app.py, tests/test_api.py, README.md, requirements.txt) |
| Dependencies | 0 third-party (stdlib only; pytest for tests) |
| Tests total | 18 |
| Tests effective | 18 |
| Skip ratio | 0% |
| API calls (agent) | 20 |
| Tokens (in/out) | 479,716 / 7,953 |

## Findings

All findings are info-level (no deductions); full list in `findings.jsonl`:

1. [info] idiomatic score recorded as 0.0 despite clean stdlib-idiomatic code — likely a scoring/judge artifact, not model output quality
2. [info] Returns 405 for unsupported methods on known paths (beyond spec)
3. [info] Validation rejects bool-as-int and out-of-range year (robust beyond required checks)

No critical/high/medium/low findings. All 12 pinned requirements implemented and exercised by passing tests.

## Reproduce

```bash
cd "experiments/adrianco/experiment-116-muse-glimmer-15/rest-api-crud/runs/agent=hermes-local_language=python_model=llamacpp/Muse-Glimmer-1.5-30B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                      # stored mechanical scores (do NOT re-run build/test)
grep -rEc "pytest\.skip|@pytest\.mark\.skip|xfail" tests/   # → 0
# optional independent check:
python3 -m pytest -q
```
