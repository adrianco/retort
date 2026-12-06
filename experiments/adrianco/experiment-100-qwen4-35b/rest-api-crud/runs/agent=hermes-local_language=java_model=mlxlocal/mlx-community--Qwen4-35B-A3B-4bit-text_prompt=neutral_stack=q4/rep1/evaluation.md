# Evaluation: agent=hermes-local language=java model=Qwen4-35B-A3B-4bit prompt=neutral stack=q4 · rep 1

## Summary

- **Factors:** language=java, agent=hermes-local, model=mlxlocal/mlx-community--Qwen4-35B-A3B-4bit-text, prompt=neutral, stack=q4, framework=Javalin
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`, R1–R12)
- **Tests:** 11 passed / 0 failed / 0 skipped (11 effective)
- **Build:** pass — from `test_coverage=1.0` in `scores.json` (build + all tests ran green)
- **Lint:** pass — `code_quality=1.0` in `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 5 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 2 low, 3 info)

Scores (from `scores.json`, inline gate — run not yet in `retort.db`): code_quality=1.0, test_coverage=1.0, defect_rate=1.0, maintainability=0.917, idiomatic=0.5, token_efficiency=0.0076.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `BookController.java:54` create() → `BookRepository.java:50` create(); test `testCreateBook` |
| R2 | GET /books lists all books | ✓ implemented | `BookController.java:20` list() → `BookRepository.java:110` findAll(); test `testListBooks` |
| R3 | GET /books supports ?author= filter | ✓ implemented | `BookController.java:21` queryParam("author") → `BookRepository.java:120`; test `testFilterByAuthor` (substring match, see findings) |
| R4 | GET /books/{id} returns one book (404 if absent) | ✓ implemented | `BookController.java:30` getById() with NOT_FOUND branch; tests `testGetBookById`, `testGetNonexistentBook` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `BookController.java:90` update() → `BookRepository.java:136`; test `testUpdateBook` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `BookController.java:120` delete() → `BookRepository.java:169`; test `testDeleteBook` |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `App.java:30` `jdbc:sqlite:books.db`; `BookRepository.initSchema` CREATE TABLE |
| R8 | JSON responses with appropriate status codes | ✓ implemented | `ctx.json(...)` + `HttpStatus` 201/200/404/400/409/204 throughout `BookController.java` |
| R9 | Validation: title and author required | ✓ implemented | `BookController.java:58-68` rejects missing title/author with 400; tests `testCreateBookMissingTitle`, `testCreateBookMissingAuthor` |
| R10 | GET /health health check | ✓ implemented | `App.java:50` app.get("/health") → 200 `{status:UP}`; test `testHealthEndpoint` |
| R11 | README with setup & run instructions | ✓ implemented | `README.md` (6.1 KB), Features/setup/run sections |
| R12 | At least 3 unit/integration tests | ✓ implemented | 11 @Test methods in `BookApiTest.java`; `test_coverage=1.0` |

No prompt-factor (`P*`) requirements: `prompts/neutral.md` prescribes no methodology beyond "include tests", already covered by R12.

## Build & Test

Not re-run — stored scores used per skill (compiled/JVM re-run is the slow path).

```text
# scores.json
test_coverage = 1.0   → build + all tests passed
code_quality  = 1.0   → lint/quality clean
defect_rate   = 1.0   → build+test succeeded
```

```text
# agent self-report (_agent_stdout.log) — corroborating, not the gate
BUILD SUCCESS — 11 tests, 0 failures, 0 errors
Live API smoke test: 12/12 endpoints behaved as expected
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (Java, source+test) | 1022 |
| Source files (.java) | 5 |
| Maven dependencies (`<artifactId>`) | 10 |
| Tests total | 11 |
| Tests effective | 11 |
| Skip ratio | 0% |
| Agent API calls / total tokens | 52 / 2,207,153 |

## Findings

Top 5 by severity (full list in `findings.jsonl`):

1. [low] PUT /books/{id} validates title but not author — inconsistent with create() (`BookController.java:97-101`)
2. [low] `year` NULL read as 0 in `mapRowToBook` via `rs.getInt` (`BookRepository.java:192`)
3. [info] ?author= filter is a case-insensitive substring match done in Java (`BookRepository.java:120-121`)
4. [info] enhancement: 11 integration tests, far exceeding the required 3
5. [info] enhancement: duplicate-ISBN handling returns 409 (`BookController.java:74-79`)

No critical/high/medium findings. All 12 pinned requirements implemented with tests; the two low findings are minor robustness/consistency nits, not spec violations.

## Reproduce

```bash
cd "experiments/adrianco/experiment-100-qwen4-35b/rest-api-crud/runs/agent=hermes-local_language=java_model=mlxlocal/mlx-community--Qwen4-35B-A3B-4bit-text_prompt=neutral_stack=q4/rep1"
cat scores.json                                   # stored build/test/lint scores (do not re-run)
grep -rcE "@Test" src/test --include="*.java"     # test count (minus @TestMethodOrder line)
grep -rnE "@Disabled|@Ignore|assumeTrue" src      # skip detection (0)
find src -name '*.java' | xargs wc -l | tail -1   # LOC
```
