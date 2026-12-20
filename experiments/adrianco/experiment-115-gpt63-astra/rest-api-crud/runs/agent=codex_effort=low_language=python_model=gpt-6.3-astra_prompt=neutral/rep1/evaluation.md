# Evaluation: agent=codex effort=low language=python model=gpt-6.3-astra prompt=neutral · rep 1

## Summary

- **Factors:** language=python, model=gpt-6.3-astra, agent=codex, effort=low, prompt=neutral
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 4 passed / 0 failed / 0 skipped (4 effective)
- **Build:** pass — from stored scores (test_coverage=0.91, defect_rate=1.0 in scores.json)
- **Lint:** pass — code_quality=0.7889 from scores.json
- **Architecture:** see `summary/index.md`
- **Findings:** 2 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 1 info)

Scores read from `scores.json` (inline gate output), not re-run per the skill:
`test_coverage=0.91`, `defect_rate=1.0`, `code_quality=0.7889`,
`maintainability=0.9416`, `idiomatic=0.80`, `token_efficiency=0.0348`.
A single-file, zero-dependency stdlib WSGI implementation that cleanly satisfies
the full spec. The prompt factor (`neutral`) prescribes no methodology and adds
no checkable instructions beyond "include tests", already covered by R12.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `app.py:69-72,80-81` INSERT + 201 + Location; `test_app.py:37` |
| R2 | GET /books lists all | ✓ implemented | `app.py:57-59` SELECT ORDER BY id; `test_app.py:52` |
| R3 | GET /books ?author= filter | ✓ implemented | `app.py:54-56` WHERE author=?; `test_app.py:53-54` |
| R4 | GET /books/{id} single | ✓ implemented | `app.py:61-64,77-82` SELECT WHERE id, 404 if absent; `test_app.py:39,45` |
| R5 | PUT /books/{id} update | ✓ implemented | `app.py:73-75` UPDATE; `test_app.py:41-43` |
| R6 | DELETE /books/{id} delete | ✓ implemented | `app.py:65-68` DELETE + 404; `test_app.py:44,47` |
| R7 | SQLite persistence | ✓ implemented | `app.py:86-90` CREATE TABLE books; `sqlite3.connect` |
| R8 | JSON + correct status codes | ✓ implemented | `app.py:98-108` json.dumps + HTTPStatus; 201/200/400/404/405/500 |
| R9 | Validate title/author required | ✓ implemented | `app.py:23-27` ValueError->400; `test_app.py:56-61` |
| R10 | GET /health | ✓ implemented | `app.py:38-41` {"status":"ok"}; `test_app.py:33-34` |
| R11 | README with setup/run | ✓ implemented | `README.md:1-32` setup, run, curl examples |
| R12 | ≥3 unit/integration tests | ✓ implemented | `test_app.py` 4 tests; test_coverage=0.91 (>0) |

No prompt-factor (`P*`) requirements: `prompts/neutral.md` is methodology-neutral.

## Build & Test

Not re-run — stored scores used per evaluate-run step 2.

```text
scores.json
test_coverage = 0.91   (build + all tests passed; 91% line coverage)
defect_rate   = 1.0    (build + test succeeded)
```

```text
python3 -m unittest -v   (per README; 4 tests, all pass per stored scores)
test_health, test_lifecycle, test_filter, test_invalid_input
0 skipped (grep for skip/xfail markers: 0 matches)
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 178 (app.py 117 + test_app.py 61) |
| Files | 11 (incl. logs, .coverage, scores) |
| Dependencies | 0 (standard library only) |
| Tests total | 4 |
| Tests effective | 4 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

Full list in `findings.jsonl`:

1. [low] ISBN format not validated beyond type — `app.py:31-32` (beyond-spec; R9 satisfied)
2. [info] Error-handling branches uncovered (coverage 0.91) — `app.py:101-102`, `113-117`

No critical/high/medium findings. All 12 pinned requirements implemented and
tested; no skipped or disabled tests.

## Reproduce

```bash
cd "experiments/adrianco/experiment-115-gpt63-astra/rest-api-crud/runs/agent=codex_effort=low_language=python_model=gpt-6.3-astra_prompt=neutral/rep1"
cat scores.json                                   # stored build/test/lint scores
grep -cE "def test_" test_app.py                  # 4 tests
grep -rEn "skip|xfail" --include=*.py . | wc -l   # 0 skips
python3 -m unittest -v                            # optional: re-run tests (builds too)
```
