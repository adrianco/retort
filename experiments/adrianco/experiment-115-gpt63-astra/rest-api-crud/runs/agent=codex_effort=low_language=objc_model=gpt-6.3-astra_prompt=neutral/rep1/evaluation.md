# Evaluation: rest-api-crud · agent=codex effort=low language=objc model=gpt-6.3-astra prompt=neutral · rep 1

## Summary

- **Factors:** language=objc, model=gpt-6.3-astra, agent=codex, effort=low, prompt=neutral, framework=unknown
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** all pass / 0 failed / 0 skipped (4 test methods effective) — `test_coverage=1.0` from `scores.json`
- **Build:** pass (`clang -fobjc-arc`, from `test_coverage=1.0` — scorer built + ran the suite)
- **Lint:** pass — `code_quality=0.78` from `scores.json` (built clean under `-Wall -Wextra`)
- **Architecture:** see `summary/index.md`
- **Findings:** 2 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 2 info)

The prompt factor is `neutral`, which prescribes no methodology and adds no checkable instruction (`P*` list empty). TASK.md's requirements are pinned in `REQUIREMENTS.json` and used verbatim.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `main.m:55,64` INSERT…RETURNING *, 201; `test_books.py:38` |
| R2 | GET /books lists all | ✓ implemented | `main.m:72` SELECT…ORDER BY id; `test_books.py:50` |
| R3 | GET /books ?author= filter | ✓ implemented | `main.m:69-72` binds author param; `test_books.py:51-52` |
| R4 | GET /books/{id} single (404 if absent) | ✓ implemented | `main.m:75`; `test_books.py:40,44` |
| R5 | PUT /books/{id} updates | ✓ implemented | `main.m:65` UPDATE…RETURNING *; `test_books.py:42` |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `main.m:75` DELETE…RETURNING *; `test_books.py:43` |
| R7 | Data in SQLite | ✓ implemented | `main.m:147-149` sqlite3_open + CREATE TABLE books |
| R8 | JSON responses + correct codes | ✓ implemented | `main.m:9-24` reply() sets application/json; 200/201/400/404/405/413/500 |
| R9 | Validation: title+author required | ✓ implemented | `main.m:26-41` validBook; `test_books.py:54-58` test_invalid |
| R10 | GET /health | ✓ implemented | `main.m:46-47`; `test_books.py:16` setUp asserts status ok |
| R11 | README with setup/run | ✓ implemented | `README.md` — build, run, routes, request format |
| R12 | ≥3 tests | ✓ implemented | 4 test methods, `test_coverage=1.0` |

## Build & Test

Not re-run — stored scorer results used per skill guidance.

```text
scores.json
test_coverage=1.0   → clang build succeeded AND all tests passed
code_quality=0.78   → built clean under -Wall -Wextra (Makefile:2)
defect_rate=1.0     → build+test succeeded
maintainability=0.667  idiomatic=0.72  token_efficiency=0.024
```

```text
make test  →  python3 -m unittest -v test_books.py
4 tests: test_lifecycle, test_filter_and_restart, test_invalid, test_missing
0 skipped (grep: no unittest.skip/skipTest markers)
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 173 (main.m) + 55 (test_books.py) = 228 |
| Files | 4 (main.m, test_books.py, Makefile, README.md) |
| Dependencies | 0 external (Foundation, CFNetwork, CoreFoundation, libsqlite3 — all macOS-supplied) |
| Tests total | 4 |
| Tests effective | 4 |
| Skip ratio | 0% |
| Build duration | not separately measured (folded into test gate) |

## Findings

Top findings (full list in `findings.jsonl`) — no defects; both info-level:

1. [info] Added `--socket-stdin` single-request mode for hermetic testing (`main.m:144,154`)
2. [info] Validation + parameterized-SQL hardening beyond the minimum (`main.m:26-41,84-88`)

## Notes

- The trailing `_agent_stderr.log` lines show a post-turn `codex exec` approval-request rejection; it is after the work completed (binary built, `succeeded=true`, `test_coverage=1.0`) and is not a defect in the generated code.
- `token_efficiency=0.024` is low, but that is a cost/efficiency signal for the run, not a conformance defect.

## Reproduce

```bash
cd "experiments/adrianco/experiment-115-gpt63-astra/rest-api-crud/runs/agent=codex_effort=low_language=objc_model=gpt-6.3-astra_prompt=neutral/rep1"
cat scores.json                                   # stored build/test/lint scores
grep -cE "def test_" test_books.py                # test count (4)
grep -rEc "unittest\.skip|skipTest" test_books.py # skips (0)
# Optional full rebuild (not required — scores.json authoritative):
# make test
```
