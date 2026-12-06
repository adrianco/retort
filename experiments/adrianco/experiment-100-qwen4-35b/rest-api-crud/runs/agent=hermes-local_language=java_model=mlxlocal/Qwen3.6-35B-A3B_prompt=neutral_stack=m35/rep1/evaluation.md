# Evaluation: agent=hermes-local language=java model=Qwen3.6-35B-A3B prompt=neutral stack=m35 · rep 1

## Summary

- **Factors:** language=java, model=mlxlocal/Qwen3.6-35B-A3B, agent=hermes-local, prompt=neutral, stack=m35, framework=Spring Boot 3.3.5 (JPA + SQLite)
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list `REQUIREMENTS.json`)
- **Tests:** 13 passed / 0 failed / 0 skipped (13 effective)
- **Build:** pass — from `test_coverage=1.0` in `scores.json` (build + all tests passed)
- **Lint:** pass — `code_quality=1.0` in `scores.json`
- **Architecture:** `summary/` not generated — `run-summary` skill unavailable in this session
- **Findings:** 2 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 1 info)

Scores read from `scores.json` (inline gate), not re-run: `test_coverage=1.0`,
`code_quality=1.0`, `defect_rate=1.0`, `maintainability=0.956`, `idiomatic=0.70`,
`token_efficiency=0.0070`. The agent's own stdout corroborates: `mvn test` exited 0,
all 13 tests pass.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `BookController.java:34 createBook` → `BookService.java:22` persists all four fields |
| R2 | GET /books lists all books | ✓ implemented | `BookController.java:46 getAllBooks` → `BookService.getAllBooks` |
| R3 | GET /books ?author= filter | ✓ implemented | `BookController.java:48` branches on `author`; `BookRepository.java:12 findByAuthor` |
| R4 | GET /books/{id} single book, 404 if absent | ✓ implemented | `BookController.java:57 getBookById` returns 404 `Map.of("error", ...)` when empty |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `BookController.java:67 updateBook` → `BookService.java:38` patches non-null fields |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `BookController.java:86 deleteBook` → `BookService.java:58`, returns 204 |
| R7 | Data stored in SQLite/embedded DB | ✓ implemented | `pom.xml:34 sqlite-jdbc`; `application.properties:1 jdbc:sqlite:books.db` + Hibernate SQLiteDialect |
| R8 | JSON responses + appropriate status codes | ✓ implemented | `ResponseEntity` 201/200/404/400/204 across `BookController` |
| R9 | Validation: title and author required | ✓ implemented | `BookController.java:36-41` rejects blank title/author with 400 |
| R10 | GET /health endpoint | ✓ implemented | `HealthController.java:16 health()` returns `{"status":"UP"}` |
| R11 | README with setup and run instructions | ✓ implemented | `README.md` — prerequisites, `mvn clean package` / `spring-boot:run`, curl examples |
| R12 | At least 3 unit/integration tests | ✓ implemented | `BookApiApplicationTests.java` — 13 `@Test`, `test_coverage=1.0` |

## Build & Test

```text
# not re-run — read from scores.json (inline eval gate)
test_coverage = 1.0   -> build succeeded + all tests passed
code_quality  = 1.0
defect_rate   = 1.0
```

```text
# agent _agent_stdout.log
Ad-hoc verification: ran `hermes-verify-book-api.sh` -> `mvn test` exited 0, all 13 tests pass.
```

13 `@Test` methods in `BookApiApplicationTests.java`; MockMvc integration tests cover
health, create (success + missing title + missing author), get-by-id (found + 404),
list (empty + author filter), update (success + 404 + empty-body 400), delete (success + 404).
No `@Disabled`, `@Ignore`, or `assumeTrue` — 0 skips.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only, src/main) | 363 |
| Lines of code (tests, src/test) | 279 |
| Source + resource files (no build artifacts) | 11 Java + 2 properties + pom.xml + README.md |
| Dependencies (pom.xml) | 5 (web, data-jpa, sqlite-jdbc, hibernate-community-dialects, starter-test) |
| Tests total | 13 |
| Tests effective | 13 |
| Skip ratio | 0% |

## Findings

Full list in `findings.jsonl`:

1. [low] Not-found signalled via generic `RuntimeException` caught broadly in `updateBook`/`deleteBook` — an unrelated runtime failure would be mapped to 404.
2. [info] Duplicate ISBN (`@Column(unique=true)`) surfaces as 500 rather than 409/400 — not required by the spec; noted as a hardening opportunity.

No critical, high, or medium findings. This is a clean, spec-conformant run.

## Reproduce

```bash
cd "experiments/adrianco/experiment-100-qwen4-35b/rest-api-crud/runs/agent=hermes-local_language=java_model=mlxlocal/Qwen3.6-35B-A3B_prompt=neutral_stack=m35/rep1"
cat scores.json                      # stored mechanical scores (build/test/lint)
cat ../../../REQUIREMENTS.json        # pinned 12-item checklist (walk up to task dir)
grep -rc "@Test" src/test             # 13
grep -rnE "@Disabled|@Ignore|assumeTrue" src/   # none
# build/test NOT re-run: test_coverage=1.0 already in scores.json
```
