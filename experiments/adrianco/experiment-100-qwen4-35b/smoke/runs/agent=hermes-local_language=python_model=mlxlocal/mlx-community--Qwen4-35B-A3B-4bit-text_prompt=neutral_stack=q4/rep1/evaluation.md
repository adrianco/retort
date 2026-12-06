# Evaluation: agent=hermes-local language=python model=Qwen4-35B-A3B-4bit stack=q4 · rep 1

## Summary

- **Factors:** language=python, agent=hermes-local, model=mlxlocal/mlx-community--Qwen4-35B-A3B-4bit-text, prompt=neutral, stack=q4
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`, R1–R12)
- **Tests:** 27 passed / 0 failed / 0 skipped (27 effective)
- **Build:** pass — not re-run (defect_rate=1.0, test_coverage=0.95 from `scores.json`)
- **Lint:** pass — code_quality=0.8333 from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 2 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 2 info)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `book_api/routes.py:111 create_book` INSERTs all four fields; test `test_create_book_returns_201_and_persists_fields` |
| R2 | GET /books lists all books | ✓ implemented | `book_api/routes.py:88 list_books`; test `test_list_books_returns_all_created_books` |
| R3 | GET /books ?author= filter | ✓ implemented | `book_api/routes.py:91-96` filters by `author`; test `test_list_books_filter_by_author_returns_only_matches` |
| R4 | GET /books/{id} single book (404 if absent) | ✓ implemented | `book_api/routes.py:102 get_book` returns 404 on miss; tests `test_get_existing_book...`, `test_get_missing_book_returns_404` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `book_api/routes.py:128 update_book` (partial update); test `test_update_book_returns_updated_book` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `book_api/routes.py:150 delete_book`; test `test_delete_book_removes_it_from_the_collection` |
| R7 | Data stored in SQLite | ✓ implemented | `book_api/db.py:15-24` SQLite schema; connection in `connect`/`get_db` |
| R8 | JSON responses + appropriate status codes | ✓ implemented | `jsonify` everywhere; 201/200/404/400/405/500 across `routes.py` + `app.py:34-43` error handlers |
| R9 | Validation: title and author required | ✓ implemented | `book_api/routes.py:60-63` REQUIRED_FIELDS check; tests `test_create_book_missing_title_is_rejected`, `..._missing_author...`, `..._empty_title...` |
| R10 | GET /health health check | ✓ implemented | `book_api/routes.py:82 health` returns `{status: "ok"}`; test `test_health_returns_ok` |
| R11 | README with setup + run instructions | ✓ implemented | `README.md` (venv setup, `pip install`, `python run.py`, endpoint docs) |
| R12 | >= 3 unit/integration tests | ✓ implemented | `tests/test_book_api.py` 27 tests, test_coverage=0.95 |

No prompt-factor requirements: `prompts/neutral.md` is deliberately non-prescriptive ("whatever approach you judge best") and adds no checkable instruction beyond R12.

## Build & Test

Build/test were **not re-run** — stored mechanical scores stand in (per the skill, re-running the toolchain is pure duplication):

```text
scores.json (inline gate scores for this run)
  test_coverage   = 0.95   (build + tests passed; coverage 95%)
  defect_rate     = 1.0    (build + test succeeded)
  code_quality    = 0.8333
  maintainability = 0.9208
  idiomatic       = 0.88
  token_efficiency= 0.0046
```

Agent's own verification (`_agent_stdout.log`): "27/27 tests pass (99% coverage) … Live server smoke test: booted run.py and exercised every endpoint via curl". Skip scan over `tests/` found 0 skips.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source + tests) | 586 |
| Files (source + tests + entry) | 7 |
| Runtime dependencies | 1 (flask) |
| Tests total | 27 |
| Tests effective | 27 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

Top 5 by severity (full list in `findings.jsonl`):

1. [info] Validation exceeds the spec — `routes.py:38-58` rejects unknown fields and type-checks `year`/`isbn`
2. [info] JSON error handlers for framework errors — `app.py:34-43` renders 404/405/500 as JSON

No correctness, build, test, or requirement defects found.

## Reproduce

```bash
cd "experiments/adrianco/experiment-100-qwen4-35b/smoke/runs/agent=hermes-local_language=python_model=mlxlocal/mlx-community--Qwen4-35B-A3B-4bit-text_prompt=neutral_stack=q4/rep1"
cat scores.json                                   # stored build/test/lint scores (no re-run)
cat ../../../../REQUIREMENTS.json                 # pinned R1-R12 checklist
grep -rcE "^def test_" tests/test_book_api.py     # 27 tests
grep -rE "pytest\.skip|@pytest\.mark\.skip|xfail" tests/ | wc -l   # 0 skips
```
