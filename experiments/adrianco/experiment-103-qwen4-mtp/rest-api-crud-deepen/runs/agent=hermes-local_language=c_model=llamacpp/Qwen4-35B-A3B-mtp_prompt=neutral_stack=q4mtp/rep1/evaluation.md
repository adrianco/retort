# Evaluation: agent=hermes-local language=c model=llamacpp/Qwen4-35B-A3B-mtp prompt=neutral stack=q4mtp · rep 1

## Summary

- **Factors:** language=c, model=llamacpp/Qwen4-35B-A3B-mtp, agent=hermes-local, prompt=neutral, stack=q4mtp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Prompt factor (neutral):** satisfied — tests included that demonstrate the requirements (P1)
- **Tests:** ~40 assertions passed / 0 failed / 0 skipped (all effective); `test_coverage=1.0`
- **Build:** pass — `make` clean build with `-Wall -Wextra` (from `scores.json`/stdout; not re-run)
- **Lint:** pass — `code_quality=0.78`, zero compiler warnings reported
- **Architecture:** `run-summary` skill unavailable in this environment; single-file layout summarized below
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info)

## Requirements

All scores read from `scores.json` (`test_coverage=1.0`, `defect_rate=1.0`) — build/test not re-run per skill.

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates book (title, author, year, isbn) | ✓ implemented | `src/bookserver.c:828` handle_create; test `run_tests.sh:91-100` |
| R2 | GET /books lists all | ✓ implemented | `src/bookserver.c:793` handle_list; test `run_tests.sh:115-117` |
| R3 | GET /books ?author= filter | ✓ implemented | `src/bookserver.c:797-800` LIKE filter; test `run_tests.sh:119-128` |
| R4 | GET /books/{id} single (404 if absent) | ✓ implemented | `src/bookserver.c:874` handle_get; test `run_tests.sh:131-138` |
| R5 | PUT /books/{id} updates | ✓ implemented | `src/bookserver.c:885` handle_update; test `run_tests.sh:141-151` |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `src/bookserver.c:932` handle_delete; test `run_tests.sh:154-162` |
| R7 | Data stored in SQLite | ✓ implemented | `src/bookserver.c:441` db_init, `sqlite3_open`/prepared stmts |
| R8 | JSON responses + correct HTTP codes | ✓ implemented | `src/bookserver.c:523` status_text (200/201/204/400/404/405/500); send_json |
| R9 | Validation: title & author required | ✓ implemented | `src/bookserver.c:391-405` parse_book_input; test `run_tests.sh:103-112` |
| R10 | GET /health endpoint | ✓ implemented | `src/bookserver.c:788` handle_health; test `run_tests.sh:86-88` |
| R11 | README with setup/run instructions | ✓ implemented | `README.md` build/run/endpoints sections |
| R12 | At least 3 unit/integration tests | ✓ implemented | `tests/run_tests.sh` ~40 assertions; `test_coverage=1.0` |

## Build & Test

Not re-run — per skill, stored scores stand in for the toolchain.

```text
make            # cc -std=c11 -Wall -Wextra -O2 -o bookserver src/bookserver.c -lsqlite3
=> clean build, zero warnings (agent stdout; code_quality=0.78)
```

```text
make test       # bash tests/run_tests.sh
=> passed: ~40  failed: 0  (ALL TESTS PASSED); test_coverage=1.0, defect_rate=1.0
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 1101 (`src/bookserver.c`) |
| Test script lines | 193 (`tests/run_tests.sh`) |
| Files (source+test) | 2 (+ Makefile, README) |
| Dependencies | 1 (libsqlite3) |
| Tests total | ~40 assertions |
| Tests effective | ~40 (0 skipped) |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

No findings at or above `medium`. Three info-level observations (full list in `findings.jsonl`):

1. [info] Single-file 1101-line implementation (maintainability=0.667)
2. [info] `?author=` uses case-insensitive substring (LIKE) match — reasonable superset of spec
3. [info] Single-threaded blocking accept loop — not a spec requirement

## Reproduce

```bash
cd "experiments/adrianco/experiment-103-qwen4-mtp/rest-api-crud-deepen/runs/agent=hermes-local_language=c_model=llamacpp/Qwen4-35B-A3B-mtp_prompt=neutral_stack=q4mtp/rep1"
cat scores.json            # stored mechanical scores (build/test/lint)
make && make test          # optional re-verify (not required; build + ~40 assertions)
```
