# Evaluation: rest-api-crud · c · llamacpp/Qwen4-35B-A3B · q4cpp · rep 1

## Summary

- **Factors:** language=c, model=llamacpp/Qwen4-35B-A3B, agent=hermes-local, prompt=neutral, stack=q4cpp, effort=default
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 102 CHECKs across 3 suites, all pass / 0 failed / 0 skipped (102 effective) — see note
- **Build:** pass — `make` compiles with `-Wall -Wextra -Werror`, zero warnings (test_coverage=1.0 from scores.json)
- **Lint:** pass — code_quality=1.0 from scores.json
- **Architecture:** `run-summary` skill not available in this environment; module overview inlined below
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 4 info)

Scores read from `{run_dir}/scores.json` (inline-gate source): `test_coverage=1.0`,
`defect_rate=1.0`, `code_quality=1.0`, `maintainability=0.5156`, `idiomatic=0.82`,
`token_efficiency=0.0135`. `test_coverage=1.0` ⇒ the build succeeded and every test
executed and passed. Build/test/lint were NOT re-run (per skill step 2). The `retort.db`
row for this cell was not populated (inline gate), so `scores.json` is the authority.

> **Test count note:** the suite reports **161 CHECKs** at runtime (agent stdout:
> `161 checks, 0 failures — PASS`); the 102 figure counts only the static `CHECK(`
> call sites — many run inside loops (e.g. the 10-case validation table), so the
> runtime count is higher. Either way: 0 failures, 0 skips.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `src/api.c:399` `handle_create` → `src/store.c:165` `store_create`; test_api.c:185 (201 + Location) |
| R2 | GET /books lists all books | ✓ implemented | `src/api.c:366` `handle_list` → `src/store.c:253` `store_list`; test_api.c:284 (4 books) |
| R3 | GET /books ?author= filter | ✓ implemented | `src/api.c:373` reads `author`; `src/store.c:271` `WHERE lower(author)=lower(?)`; test_api.c:292 |
| R4 | GET /books/{id} by id (404 if absent) | ✓ implemented | `src/api.c:465` `handle_get`; `store_get` rc==1→404; test_api.c:197/204 (200 + 999→404) |
| R5 | PUT /books/{id} updates | ✓ implemented | `src/api.c:479` `handle_update` → `src/store.c:329` `store_update`; test_api.c:312 |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `src/api.c:507` `handle_delete` → `src/store.c:390` `store_delete` (204/404); test_api.c:355 |
| R7 | Data stored in SQLite | ✓ implemented | `src/store.c:48` `sqlite3_open_v2` file-backed, parameterized stmts; schema `src/store.c:63` |
| R8 | JSON responses + correct status codes | ✓ implemented | `book_to_json` api.c:36, `respond_error` api.c:17; 200/201/204/400/404/405/500 throughout |
| R9 | Validation: title & author required | ✓ implemented | `src/api.c:226-258` reject missing/blank title/author (400); test_api.c:215 validation table |
| R10 | GET /health health check | ✓ implemented | `src/api.c:353` `handle_health` → `{"status":"ok"}` 200; test_api.c:170 |
| R11 | README.md with setup/run instructions | ✓ implemented | `README.md` (143 lines) — Requirements/Build/Run/API sections |
| R12 | ≥3 unit/integration tests | ✓ implemented | 3 suites: `tests/test_json.c`, `tests/test_store.c`, `tests/test_api.c`; test_coverage=1.0 |

No partial, missing, or cannot-verify requirements. No prompt-factor (`P*`) requirements:
`prompts/neutral.md` prescribes no methodology beyond "include tests", already covered by R12.

## Build & Test

Not re-run — stored scores used (skill step 2). Reference commands from `Makefile`:

```text
make                 # cc -std=gnu11 -O2 -Wall -Wextra -Werror ... -lsqlite3 -pthread -lm
                     # scores.json test_coverage=1.0 ⇒ build clean, no warnings
```

```text
make test            # ./bin/test_runner
                     # agent stdout: "161 checks, 0 failures — PASS"
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source, src/*.c+*.h) | 2870 |
| Lines of code (tests) | 804 |
| Files (excl build/, bin/, .git/) | 27 |
| Dependencies (external) | 1 (libsqlite3; + system pthread/libm) |
| Tests total (runtime checks) | 161 |
| Tests effective (passed+failed) | 161 |
| Skip ratio | 0% |
| Build duration | not measured (not re-run) |

## Findings

All 4 findings are `info` (0 critical/high/medium/low) — the run is clean against the spec:

1. [info] Hand-rolled strict JSON parser (surrogate pairs, leading-zero rejection) — beyond spec
2. [info] Correct REST semantics: 405 `Allow` + 201 `Location` headers — beyond spec
3. [info] Extra year/isbn type validation — stricter than the title/author-only requirement
4. [info] maintainability=0.52 from large single-file units (json.c 829, http.c 733); correctness unaffected

## Reproduce

```bash
cd "$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
# scores (authoritative, inline gate):
cat scores.json
# requirements (pinned, shared across all runs of this task):
cat ../../../../../REQUIREMENTS.json
# re-run build+tests only if re-scoring an un-scored archive:
make && make test
```
