# Evaluation: agent=hermes-local language=c model=llamacpp/Muse-Glimmer-1.5-30B prompt=neutral stack=q4cpp · rep 1

## Summary

- **Factors:** language=c, model=llamacpp/Muse-Glimmer-1.5-30B, agent=hermes-local, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`, R1–R12)
- **Tests:** 8 passed / 0 failed / 0 skipped (8 effective)
- **Build:** pass — `test_coverage=1.0`, `defect_rate=1.0` from `scores.json`
- **Lint:** pass — `code_quality=0.889` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 3 info)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `main.c:121 handle_create`, `main.c:232 route`, `db.c:43 db_create` |
| R2 | GET /books lists all books | ✓ implemented | `main.c:140 handle_list`, `main.c:233`, `db.c:94 db_list` |
| R3 | GET /books ?author= filter | ✓ implemented | `main.c:147` parses `author=` (URL-decoded); `db.c:96-97` WHERE author=? COLLATE NOCASE; test `tests/test_api.py:83` |
| R4 | GET /books/{id} (404 if absent) | ✓ implemented | `main.c:180 handle_get` returns 404 on r==0; `db.c:76 db_get`; test `:93` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `main.c:190 handle_update`; `db.c:131 db_update` (404 if no rows); test `:98` |
| R6 | DELETE /books/{id} | ✓ implemented | `main.c:207 handle_delete` returns 204/404; `db.c:148 db_delete`; test `:117` |
| R7 | Data stored in SQLite | ✓ implemented | `db.c:12-34 db_open` + parameterized CRUD; persistence confirmed in agent smoke test |
| R8 | JSON responses + HTTP codes | ✓ implemented | `main.c:40 send_response`/`:49 send_json_obj`; codes 200/201/204/400/404/405/500 (`:19 reason`) |
| R9 | Validation: title & author required | ✓ implemented | `main.c:87-88 parse_input` rejects empty/missing with 400; tests `:107-114` |
| R10 | GET /health | ✓ implemented | `main.c:224 route` returns `{"status":"ok"}`; test `:62` |
| R11 | README with setup/run | ✓ implemented | `README.md` (endpoints, setup, run, examples, tests) |
| R12 | ≥3 unit/integration tests | ✓ implemented | `tests/test_api.py` — 8 HTTP integration tests; `test_coverage=1.0` |

No partial or missing requirements. Prompt factor `neutral` prescribes no methodology (no additional checkable `P*` instructions).

## Build & Test

Build and tests were **not re-run** — scores were read from `scores.json`
(inline eval-as-gate; the run is not yet in `retort.db`):

```text
scores.json: test_coverage=1.0  defect_rate=1.0  code_quality=0.889
             idiomatic=0.72  maintainability=0.425  token_efficiency=0.013
```

`test_coverage=1.0` ⇒ `make && make test` built the binary and all 8 tests
passed. The agent's own log corroborates: "`make && make test` — 8/8 passed".
Tests drive a real server over HTTP (`tests/test_api.py:56` spawns `./book-api`
on port 18099 against a temp DB) and exercise health, create, list/filter,
get, update, validation (7 bad-input cases), delete, and unknown route/method.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (C source: main.c+db.c+db.h) | 532 |
| Test code (test_api.py) | 142 |
| Files (source, excl. binary/db/meta) | 6 |
| Dependencies (external C libs) | 2 (sqlite3, cJSON) |
| Tests total | 8 |
| Tests effective | 8 |
| Skip ratio | 0% |
| API calls / tokens | 25 calls, 703,123 tokens (token_efficiency=0.013) |

## Findings

Top findings (full list in `findings.jsonl`):

1. [low] `malloc()` return passed directly to `sscanf` without NULL check — `main.c:271` (crash only under OOM)
2. [info] Input validation exceeds spec (type-checks, rejects fractional year) — `main.c:92-104`
3. [info] All SQL parameterized via `sqlite3_bind_*` — no injection surface — `db.c`
4. [info] Single-threaded, one-request-per-connection server — `main.c:326-337`

No requirement, build, test, or skipped-test findings.

## Reproduce

```bash
cd "experiments/adrianco/experiment-116-muse-glimmer-15/rest-api-crud/runs/agent=hermes-local_language=c_model=llamacpp/Muse-Glimmer-1.5-30B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                 # build/test/lint scores (not re-run)
cat ../../../../REQUIREMENTS.json   # pinned R1–R12 checklist
grep -rEn "\.skip\(|SkipTest|xfail" tests/   # skip detection -> 0
# Build/test (optional, slow — scores already stored):
#   make && make test           # 8/8 pass
```
