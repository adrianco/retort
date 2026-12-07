# Evaluation: rest-api-crud · c · llamacpp/Qwen4-35B-A3B-mtp · q4mtp · rep 1

## Summary

- **Factors:** language=c, model=llamacpp/Qwen4-35B-A3B-mtp, agent=hermes-local, prompt=neutral, effort=default, stack=q4mtp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** pass (unit + integration) / 0 failed / 0 skipped — `test_coverage=1.0` from `scores.json`
- **Build:** pass (`code_quality=1.0`, `defect_rate=1.0` from `scores.json`; `bookserver` binary present)
- **Lint:** pass — `code_quality=1.0`; agent reports zero compiler warnings (`-Wall -Wextra`)
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info)

Scores read from `{run_dir}/scores.json` (build/test/lint NOT re-run, per skill):
`code_quality=1.0, test_coverage=1.0, defect_rate=1.0, maintainability=0.459, idiomatic=0.8, token_efficiency=0.0136`.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `src/api.c:284 handle_create` → `src/db.c:116 db_insert`; test `test_create_and_get` |
| R2 | GET /books lists all books | ✓ implemented | `src/api.c:254 handle_list` → `src/db.c:167 db_list`; test `test_list_and_filter` |
| R3 | GET /books ?author= filter | ✓ implemented | `src/api.c:258 query_get("author")`; `src/db.c:176 WHERE lower(author)=lower(?)`; test asserts filtered results |
| R4 | GET /books/{id} single book (404 if absent) | ✓ implemented | `src/api.c:318 handle_get` → `src/db.c:226 db_get`; 404 at `api.c:323`; test checks 200/404/400 |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `src/api.c:339 handle_update` → `src/db.c:255 db_update` (existence check → 404); test `test_update` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `src/api.c:376 handle_delete` → `src/db.c:327 db_delete` (204/404); test `test_delete` |
| R7 | Data stored in SQLite | ✓ implemented | `src/db.c:4 #include <sqlite3.h>`; schema `src/db.c:56`; prepared statements throughout |
| R8 | JSON responses + correct status codes | ✓ implemented | `book_to_json` `src/api.c:159`; 201/200/204/400/404/405 across handlers; `test_routing` asserts 405 + Allow |
| R9 | Validation: title & author required | ✓ implemented | `src/api.c:182 extract_fields` rejects missing/blank/non-string title & author (400); test `test_validation` |
| R10 | GET /health health check | ✓ implemented | `src/api.c:245 handle_health` → `{"status":"ok"}`; test `test_health` |
| R11 | README with setup/run instructions | ✓ implemented | `README.md` (5.8 KB) documents `make`, `make run`, `make test`, curl examples |
| R12 | ≥3 unit/integration tests | ✓ implemented | `tests/test_api.c` 8 test functions (101 checks) + `tests/test_integration.sh` 9 endpoint checks; `test_coverage=1.0` |

No prompt-factor (`P*`) requirements: `prompt=neutral` prescribes no methodology beyond "include tests" (covered by R12).

## Build & Test

Not re-run — stored scores used per the evaluate-run skill (build/test are the slowest, duplicated step for a compiled language).

```text
scores.json: {"code_quality": 1.0, "test_coverage": 1.0, "defect_rate": 1.0,
              "maintainability": 0.459, "idiomatic": 0.8, "token_efficiency": 0.0136}
```

```text
Agent self-report (_agent_stdout.log): `make test` from clean →
101 unit checks + 43 integration checks, 0 failures, zero compiler warnings;
re-run under -fsanitize=address,undefined clean. (test_coverage=1.0 confirms build+all tests passed.)
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only, `.c`/`.h`) | 2205 |
| Lines of code (tests) | 649 |
| Files (source + tests + README/Makefile) | 16 |
| Dependencies | 1 (`libsqlite3`) |
| Tests total | 8 unit functions + 9 integration checks (101 unit assertions) |
| Tests effective | all (0 skipped) |
| Skip ratio | 0% |
| Build duration | not re-run (stored score used) |

## Findings

Top findings (full list in `findings.jsonl`) — all info-level enhancements beyond spec; no defects:

1. [info] 405 Method Not Allowed with `Allow` header beyond spec — `src/api.c:440-441,463-464`
2. [info] In-tree JSON parser with full escape/`\u`/surrogate-pair support — `src/json.c`, `tests/test_api.c:354-426`
3. [info] Hardened HTTP layer (100-continue, I/O timeouts, body/header caps, SIGPIPE-safe) — `src/http.c`

## Reproduce

```bash
cd "experiments/adrianco/experiment-104-metaharness-mtp/rest-api-crud/runs/agent=hermes-local_effort=default_language=c_model=llamacpp/Qwen4-35B-A3B-mtp_prompt=neutral_stack=q4mtp/rep1"
cat scores.json                                  # stored build/test/lint scores (not re-run)
cat ../../../REQUIREMENTS.json                   # pinned 12-requirement checklist
grep -rnE "DISABLED_|#if 0|skip\(" src tests     # skip detection (none)
# to actually rebuild/test (optional, not done here): make test
```
