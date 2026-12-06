# Evaluation: agent=hermes-local_language=c_model=mlxlocal/Qwen3.6-35B-A3B_prompt=neutral_stack=m35 · rep 1

## Summary

- **Factors:** language=c, agent=hermes-local, model=mlxlocal/Qwen3.6-35B-A3B, prompt=neutral, stack=m35 (temp 0.6, top_p 0.95, top_k 20, rep-penalty 1.0, context 262144, threshold 0.9 per `_effective_stack.json`)
- **Status:** ok — second try (repair pass; `_second_try=1.0` in retort.db run 18, status `completed`)
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`); prompt instruction P1 met
- **Tests:** 22 passed / 0 failed / 0 skipped (22 effective) — 6 test functions, from the agent's final `make test`; `test_coverage=1.0` in scores.json and retort.db
- **Build:** pass — `defect_rate=1.0` (not re-run)
- **Lint:** pass — `code_quality=0.956`, `maintainability=0.975`, `idiomatic=0.45`
- **Architecture:** see `summary/index.md`
- **Findings:** 10 items in `findings.jsonl` (0 critical, 2 high, 4 medium, 2 low, 2 info)

The repair pass changed only the Makefile. The previous attempt's code failed because a stale server held port 8080 and left a `books.db` behind (`bind: Address already in use`). The same `app.c` passed 22/22 once that process was killed. So the first attempt's failure was environmental, not a code defect.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates (title, author, year, isbn) | ✓ implemented | `app.c:handle_create_book` (227-303) INSERTs 4 fields, returns 201; test "create returns 201" |
| R2 | GET /books lists all | ✓ implemented | `app.c:handle_get_books` (161-199); test "list returns at least 2 books" |
| R3 | ?author= filter | ✓ implemented | `app.c:164-191` parameterised `WHERE author = ?`; tests "filter by author returns exactly 1 book", "filter no match returns empty array" (see `ub-query-param`) |
| R4 | GET /books/{id}, 404 if absent | ✓ implemented | `app.c:handle_get_book` (201-225); tests for 200 and 404 |
| R5 | PUT /books/{id} updates | ✓ implemented | `app.c:handle_update_book` (305-400); tests "update changes title correctly", 404, 400 |
| R6 | DELETE /books/{id} | ✓ implemented | `app.c:handle_delete_book` (402-428), uses `sqlite3_changes` for 404; tests for delete, then GET returns 404 |
| R7 | SQLite persistence | ✓ implemented | `app.c:db_init` (106-130), `books.db` file |
| R8 | JSON + correct status codes | ✓ implemented | `send_json` with Content-Type application/json; 200/201/400/404/405/500 used |
| R9 | title/author required → 400 | ✓ implemented | `app.c:247-260` (create), `344-357` (update); tests "missing title/author returns 400" |
| R10 | GET /health | ✓ implemented | `app.c:handle_health` (155-159) → `{"status":"ok"}`; test "health returns 200 with status=ok" |
| R11 | README with setup/run | ✓ implemented | `README.md` covers prerequisites (brew/apt), make, make run, make test, curl examples |
| R12 | ≥3 tests | ✓ implemented | `test_app.c`: 6 test functions, 22 assertions; test_coverage=1.0 |
| P1 | (neutral prompt) include tests that demonstrate the requirements | ✓ implemented | tests cover every route, including validation and 404 paths |

## Build & Test

Not re-run, per the skill. These scores are from `scores.json` and match retort.db run 18:

```text
test_coverage=1.0  defect_rate=1.0  code_quality=0.9556  maintainability=0.9748  idiomatic=0.45  token_efficiency=0.0551
requirement_coverage=1.0  _turns=9  _tokens=272006  _max_context_tokens=35744  _duration_seconds=58.6
```

From the agent's final `make test` (in `_hermes_session.jsonl`):

```text
=== Results: 22 passed, 0 failed ===
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 899 (app.c 608, test_app.c 291) |
| Files | 24 (excl. .swarm, dSYM) |
| Dependencies | 2 (sqlite3, cJSON) |
| Tests total | 22 assertions / 6 functions |
| Tests effective | 22 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

Top 5 by severity (full list in `findings.jsonl`):

1. [high] Unbounded Content-Length overflows the 8 KB stack body buffer (`app.c:469-482`)
2. [high] `sscanf %s` writes the method into a 16-byte buffer with no width limit (`app.c:446`)
3. [medium] `get_query_param` indexes with the difference of unrelated pointers, which is undefined behaviour (`app.c:89`)
4. [medium] `make test` runs `kill -9` on whatever process holds host port 8080 (`Makefile:39,45`)
5. [medium] Hard-coded versioned Homebrew Cellar path for cJSON (`Makefile:2-3`)

Harness note: the failure this repair fixed was a leftover server process on :8080 from the previous attempt. A playpen child that wasn't reaped turned a passing implementation into a scored failure (finding `attempt1-env-failure`).

## Reproduce

```bash
cd "{run_dir}"
cat scores.json
sqlite3 -readonly ../../../retort.db "SELECT metric_name,value FROM run_results WHERE run_id=18"
python3 -c "import json;[json.loads(l) for l in open('findings.jsonl')]"
```
