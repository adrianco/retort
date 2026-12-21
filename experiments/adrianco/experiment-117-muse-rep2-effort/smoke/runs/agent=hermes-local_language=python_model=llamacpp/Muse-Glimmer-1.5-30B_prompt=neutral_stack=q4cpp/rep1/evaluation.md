# Evaluation: hermes-local · python · llamacpp/Muse-Glimmer-1.5-30B · q4cpp · prompt=neutral · rep 1

## Summary

- **Factors:** language=python, agent=hermes-local, model=llamacpp/Muse-Glimmer-1.5-30B, stack=q4cpp, prompt=neutral
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`) + prompt instruction P1 satisfied
- **Tests:** 7 passed / 0 failed / 0 skipped (7 effective) — `test_coverage=0.92`, `defect_rate=1.0` from `scores.json`
- **Build:** pass (stdlib-only; import + test collection succeeded — `defect_rate=1.0`)
- **Lint:** n/a — `code_quality=0.79`, `idiomatic=0.72`, `maintainability=1.0` from `scores.json`
- **Architecture:** see [`summary/index.md`](summary/index.md)
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 4 info)

## Requirements

Checklist from pinned `smoke/REQUIREMENTS.json` (constant denominator = 12).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `app.py:202-211` do_POST → `BookStore.create` (`app.py:95-102`); `test_app.py:54` |
| R2 | GET /books lists all books | ✓ implemented | `app.py:190-192` → `BookStore.list` (`app.py:104-115`); `test_app.py:68` |
| R3 | GET /books supports ?author= filter | ✓ implemented | `app.py:191` parses `author`, `app.py:106-110` `LIKE ? COLLATE NOCASE`; `test_app.py:79-88` |
| R4 | GET /books/{id} returns one book (404 if absent) | ✓ implemented | `app.py:193-199`; `test_app.py:63-66`, 404 at `test_app.py:132` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `app.py:213-226` do_PUT → `BookStore.update` (`app.py:124-133`); `test_app.py:110` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `app.py:228-235` do_DELETE → `BookStore.delete` (`app.py:135-141`); `test_app.py:124` |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `sqlite3` store `app.py:79-141`; restart-persistence test `test_app.py:140-161` |
| R8 | JSON responses with appropriate status codes | ✓ implemented | `_send_json` `app.py:149-155`; 201/200/404/400/204/405 used throughout |
| R9 | Input validation: title and author required | ✓ implemented | `validate_book` `app.py:40-66`; `test_app.py:91-103` (incl. blank/whitespace/malformed JSON) |
| R10 | GET /health health-check endpoint | ✓ implemented | `app.py:188-189` returns `{"status":"ok"}`; `test_app.py:48` |
| R11 | README.md with setup and run instructions | ✓ implemented | `README.md` — Setup, Run, Endpoints, Examples, Tests sections |
| R12 | At least 3 unit/integration tests | ✓ implemented | 7 test functions in `test_app.py`; `test_coverage=0.92` (ran) |
| P1 | (neutral prompt) include tests demonstrating the implementation meets requirements | ✓ implemented | 7 integration tests exercise every endpoint against a live server |

## Build & Test

Not re-run — stored scores used per skill policy.

```text
scores.json
test_coverage = 0.92   # tests ran and passed; 92% line coverage
defect_rate   = 1.0    # build + test succeeded
code_quality  = 0.7888888888888889
maintainability = 1.0
idiomatic     = 0.72
token_efficiency = 0.01808415812335759
```

Skip scan (`grep -E "pytest\.skip|@pytest\.mark\.skip|xfail" test_app.py`): **0** — no skipped or disabled tests.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 267 (`app.py`) + 161 (`test_app.py`) = 428 |
| Files (source) | 5 (`app.py`, `test_app.py`, `README.md`, `requirements.txt`) |
| Dependencies | 1 (`pytest`, dev/test only; server is stdlib-only) |
| Tests total | 7 |
| Tests effective | 7 |
| Skip ratio | 0% |
| Line coverage | 92% |

## Findings

All 4 findings are informational (full list in `findings.jsonl`):

1. [info] E1 — Input validation exceeds spec (typed `year` range, non-empty `isbn`) — `app.py:50-65`
2. [info] E2 — PATCH /books/{id} returns 405 Method Not Allowed — `app.py:237-238`
3. [info] E3 — Dedicated SQLite-persistence-across-restart test — `test_app.py:140-161`
4. [info] C1 — do_PATCH 405 branch not exercised (the ~8% coverage gap) — `app.py:237-238`

No critical, high, medium, or low findings. Clean conformance pass.

## Reproduce

```bash
cd "experiments/adrianco/experiment-117-muse-rep2-effort/smoke/runs/agent=hermes-local_language=python_model=llamacpp/Muse-Glimmer-1.5-30B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                                   # stored build/test/lint scores (not re-run)
cat ../../../../REQUIREMENTS.json                 # pinned 12-item checklist
grep -E "pytest\.skip|@pytest\.mark\.skip|xfail" test_app.py   # skip scan → 0
grep -cE "^def test_" test_app.py                 # 7 tests
# optional, to re-verify locally:
python -m pytest -v
```
