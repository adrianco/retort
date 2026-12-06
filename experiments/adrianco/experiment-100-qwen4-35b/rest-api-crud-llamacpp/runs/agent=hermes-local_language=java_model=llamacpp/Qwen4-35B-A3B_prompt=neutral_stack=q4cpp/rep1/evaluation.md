# Evaluation: agent=hermes-local language=java model=llamacpp/Qwen4-35B-A3B prompt=neutral stack=q4cpp · rep 1

## Summary

- **Factors:** language=java, agent=hermes-local, model=llamacpp/Qwen4-35B-A3B, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 25 passed / 0 failed / 0 skipped (25 effective) — `test_coverage=1.0`
- **Build:** pass (from `scores.json` `test_coverage=1.0` / `defect_rate=1.0`; Maven build + tests ran during scoring)
- **Lint:** pass — `code_quality=1.0` from `scores.json`
- **Architecture:** run-summary skill not invocable in this session; concise summary inline below
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info)

A clean pass. Qwen4-35B-A3B produced a complete, idiomatic Java REST service (Javalin + embedded Jetty, JDBC/SQLite) implementing every requirement, with 25 passing tests and no skips. Scores (`scores.json`): `code_quality=1.0`, `test_coverage=1.0`, `defect_rate=1.0`, `maintainability=0.88`, `idiomatic=0.87`, `token_efficiency=0.012`.

> Note: this run is not yet present in `retort.db` (inline gate eval), so mechanical scores are read from `scores.json`, which is the authoritative source per the skill. Build/test/lint were **not** re-run.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `BookController.java:55-72` createBook; `BookRepository.java:48-63` INSERT |
| R2 | GET /books lists all books | ✓ implemented | `BookController.java:47-53` listBooks; `BookRepository.java:65-67` findAll |
| R3 | GET /books supports ?author= filter | ✓ implemented | `BookController.java:48-51`; `BookRepository.java:70-73` findByAuthor (case-insensitive) |
| R4 | GET /books/{id} returns one book (404 if absent) | ✓ implemented | `BookController.java:74-86` getBook; 404 at line 82 |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `BookController.java:88-111` updateBook; `BookRepository.java:80-89` update |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `BookController.java:113-124` deleteBook (204); `BookRepository.java:91-98` delete |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `BookRepository.java:29-46` JDBC `jdbc:sqlite:`; schema auto-created |
| R8 | JSON responses with appropriate HTTP codes | ✓ implemented | `ctx.json(...)` throughout; 201/200/204/400/404 (e.g. `BookController.java:69,123,163,168`) |
| R9 | Input validation: title and author required | ✓ implemented | `BookController.java:138-147` validate → 400; tested `BookApiIntegrationTest.java:102,110,118` |
| R10 | GET /health health check | ✓ implemented | `BookController.java:43-45` health → `{"status":"ok"}` |
| R11 | README.md with setup/run instructions | ✓ implemented | `README.md` — build (`mvn clean package`), run, endpoint docs |
| R12 | At least 3 unit/integration tests | ✓ implemented | 25 `@Test` methods across `BookRepositoryTest` + `BookApiIntegrationTest`; `test_coverage=1.0` |

## Build & Test

Not re-run — stored mechanical scores used per skill step 2:

```text
scores.json
{"code_quality": 1.0, "token_efficiency": 0.0117, "test_coverage": 1.0,
 "defect_rate": 1.0, "maintainability": 0.8823, "idiomatic": 0.87}
```

`test_coverage=1.0` ⇒ Maven build succeeded and all tests passed. `defect_rate=1.0` corroborates. 25 `@Test` methods, 0 disabled/ignored/assume-skips.

## Architecture (inline)

- `Main.java` — entry point; reads `PORT` / `BOOKS_DB_PATH`, wires repository + controller, starts Javalin, registers a shutdown hook.
- `BookController.java` — the six HTTP routes + `/health`; parsing, validation, status codes, error JSON.
- `BookRepository.java` — SQLite JDBC data layer; single shared connection, `synchronized` methods, schema auto-create, works with file or `:memory:` DB.
- `Book.java` / `BookRequest.java` — records for the domain model and inbound payload (`@JsonIgnoreProperties(ignoreUnknown=true)`).
- `StorageException.java` — unchecked wrapper for SQL errors.
- Tests: `BookRepositoryTest` (data layer, in-memory) + `BookApiIntegrationTest` (full HTTP against a random port, in-memory DB).

Clean layering: controller → repository → JDBC. No cross-layer leakage.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (Java, src incl. tests) | 770 |
| Source files (.java) | 8 |
| Dependencies | Javalin, Jackson, sqlite-jdbc, JUnit 5 (see `pom.xml`) |
| Tests total | 25 |
| Tests effective | 25 |
| Skip ratio | 0% |
| Agent API calls | 24 (+1 aux) |
| Tokens (in/out) | 1,062,094 / 43,094 |

## Findings

Top items (full list in `findings.jsonl`) — all beyond-spec enhancements, no deductions:

1. [info] POST returns a `Location` header for the created resource
2. [info] Malformed/empty JSON bodies return 400 with a clear message
3. [info] Non-numeric path id returns 400 rather than crashing

No requirement gaps, no skipped/disabled tests, no build/lint failures.

## Reproduce

```bash
cd "experiments/adrianco/experiment-100-qwen4-35b/rest-api-crud-llamacpp/runs/agent=hermes-local_language=java_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                      # stored mechanical scores (build+test already ran)
grep -rE "@Test" src --include="*.java" | wc -l     # 25
grep -rE "@Disabled|@Ignore|assumeTrue|assumeFalse" src --include="*.java" | wc -l   # 0
# optional full re-verify (slow): mvn -q clean package
```
