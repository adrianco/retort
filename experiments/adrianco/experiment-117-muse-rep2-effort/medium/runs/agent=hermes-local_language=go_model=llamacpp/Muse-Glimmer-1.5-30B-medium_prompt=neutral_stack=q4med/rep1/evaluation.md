# Evaluation: go · Muse-Glimmer-1.5-30B-medium · q4med · rep 1

## Summary

- **Factors:** language=go, model=llamacpp/Muse-Glimmer-1.5-30B-medium, agent=hermes-local, prompt=neutral, stack=q4med
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list `REQUIREMENTS.json`)
- **Tests:** 5 test functions, 0 skipped (5 effective); `test_coverage=0.804`, `defect_rate=1.0` from `scores.json` ⇒ build + tests passed
- **Build:** pass (not re-run — `defect_rate=1.0`, `test_coverage=0.804` from `scores.json`)
- **Lint:** pass — `code_quality=1.0` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 0 items in `findings.jsonl` (0 critical, 0 high)

Quality metrics (from `scores.json`): maintainability=0.891, idiomatic=0.55, token_efficiency=0.020. These are model/heuristic-scored quality signals, not conformance defects.

## Requirements

Checklist from the pinned `medium/REQUIREMENTS.json` (constant denominator across runs).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates book (title, author, year, isbn) | ✓ implemented | `handlers.go:42 createBook` → `store.go:74 Create`; `decodeBook` reads all 4 fields |
| R2 | GET /books lists all | ✓ implemented | `handlers.go:33 listBooks` → `store.go:85 List` |
| R3 | GET /books ?author= filter | ✓ implemented | `store.go:92-96` case-insensitive `LIKE` with escaped wildcards; test `handlers_test.go:87` |
| R4 | GET /books/{id} single (404 if absent) | ✓ implemented | `handlers.go:56 getBook`; `store.go:115` maps `ErrNoRows`→404; test `handlers_test.go:141` |
| R5 | PUT /books/{id} updates | ✓ implemented | `handlers.go:69 updateBook` → `store.go:121 Update`; test `handlers_test.go:131` |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `handlers.go:87 deleteBook` → `store.go:139 Delete` (204); test `handlers_test.go:151` |
| R7 | Data in SQLite / embedded DB | ✓ implemented | `store.go:8` `modernc.org/sqlite`; `store.go:41` schema; persistence test `handlers_test.go:162` |
| R8 | JSON responses + proper status codes | ✓ implemented | `handlers.go:141 writeJSON`; 201/200/204/400/404/500 across handlers |
| R9 | Validation: title & author required | ✓ implemented | `handlers.go:121-125 decodeBook`; test `handlers_test.go:109 TestValidation` |
| R10 | GET /health | ✓ implemented | `handlers.go:29 health` returns `{"status":"ok"}`; test `handlers_test.go:45` |
| R11 | README with setup/run instructions | ✓ implemented | `README.md` — setup, run, env vars, endpoints, examples, tests |
| R12 | ≥3 unit/integration tests | ✓ implemented | 5 test funcs in `handlers_test.go`; `test_coverage=0.804>0` |

## Build & Test

Not re-run per skill policy — stored scores stand in:

```text
scores.json: {"code_quality": 1.0, "token_efficiency": 0.0197,
              "test_coverage": 0.804, "defect_rate": 1.0,
              "maintainability": 0.8912, "idiomatic": 0.55}
# test_coverage=0.804 (>0) and defect_rate=1.0 ⇒ `go test ./...` built and passed.
```

Skip scan (`grep t.Skip` over `*.go`): 0 skipped tests.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source, go) | 331 (main 27 + handlers 145 + store 159) |
| Test LOC | 181 |
| Files (source + docs + go.mod/sum) | 10 |
| Dependencies (go.sum lines) | 43 (1 direct: `modernc.org/sqlite`; rest indirect) |
| Tests total | 5 funcs |
| Tests effective | 5 |
| Skip ratio | 0% |
| Coverage (`test_coverage`) | 80.4% |

## Findings

None. All 12 requirements implemented with test evidence; build, tests and lint pass; no skipped/disabled tests; no defects with file:line evidence. `findings.jsonl` is empty.

## Reproduce

```bash
cd "experiments/adrianco/experiment-117-muse-rep2-effort/medium/runs/agent=hermes-local_language=go_model=llamacpp/Muse-Glimmer-1.5-30B-medium_prompt=neutral_stack=q4med/rep1"
cat scores.json                                             # stored build/test/lint scores
cat ../../../../REQUIREMENTS.json                           # pinned requirement checklist
grep -rE "t\.Skip\(|t\.Skipf\(" . --include="*.go" | wc -l  # skipped tests -> 0
grep -c "^func Test" handlers_test.go                       # test functions -> 5
# (optional) go test ./...                                  # rebuilds + runs; scores say pass
```
