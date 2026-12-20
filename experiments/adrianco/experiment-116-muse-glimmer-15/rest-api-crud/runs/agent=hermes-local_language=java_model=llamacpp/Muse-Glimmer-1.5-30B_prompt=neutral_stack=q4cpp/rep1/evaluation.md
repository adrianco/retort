# Evaluation: java/hermes-local/Muse-Glimmer-1.5-30B/q4cpp · rep 1

## Summary

- **Factors:** language=java, agent=hermes-local, model=llamacpp/Muse-Glimmer-1.5-30B, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 7 passed / 0 failed / 0 skipped (7 effective)
- **Build:** pass — from `test_coverage=1.0` in scores.json (not re-run)
- **Lint:** pass — `code_quality=1.0` in scores.json
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 4 info)

Scores (from `scores.json`, computed at scoring time — not re-run): `test_coverage=1.0`, `code_quality=1.0`, `defect_rate=1.0`, `maintainability=0.959`, `idiomatic=0.72`, `token_efficiency=0.0094`.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `BookController.java:28 create`; `BookRepository.java:52 insert` (RETURN_GENERATED_KEYS); returns 201 |
| R2 | GET /books lists all | ✓ implemented | `BookController.java:34 list`; `BookRepository.java:31 findAll` |
| R3 | GET /books ?author= filter | ✓ implemented | `BookController.java:34-38`; `BookRepository.java:36 findByAuthorContaining` (LIKE); test `listFiltersByAuthorCaseInsensitively` |
| R4 | GET /books/{id} single (404) | ✓ implemented | `BookController.java:41 getById`; 404 via `BookNotFoundException`; test `getMissingBookIs404` |
| R5 | PUT /books/{id} updates | ✓ implemented | `BookController.java:48 update`; `BookRepository.java:66 update`; test `updateBook` |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `BookController.java:56 delete`; `BookRepository.java:72 deleteById`; test `deleteBook` |
| R7 | Data stored in SQLite | ✓ implemented | `application.properties` jdbc:sqlite; `schema.sql` books table; `pom.xml` org.xerial:sqlite-jdbc |
| R8 | JSON + appropriate status codes | ✓ implemented | `@RestController` JSON bodies; 201/200/204/400/404/500 via `GlobalExceptionHandler.java` |
| R9 | Validation: title+author required | ✓ implemented | `BookRequest.java:9 @NotBlank`; `@Valid` on create/update; test `createValidatesTitleAndAuthor` |
| R10 | GET /health | ✓ implemented | `HealthController.java:11 /health` → `{"status":"UP"}`; test `healthReturnsUp` |
| R11 | README with setup/run | ✓ implemented | `README.md` — endpoints, `mvn test`, `mvn spring-boot:run`, config, package |
| R12 | ≥3 unit/integration tests | ✓ implemented | `BookApiIntegrationTest.java` — 7 `@Test` methods, `test_coverage=1.0` |

## Build & Test

Not re-run — stored scores used per the skill (compiled/JVM re-runs are the slow path).

```text
scores.json: test_coverage=1.0  code_quality=1.0  defect_rate=1.0
=> build succeeded, all 7 integration tests passed, no lint failures
```

Tests are real end-to-end (`@SpringBootTest` RANDOM_PORT + temp-file SQLite via `@DynamicPropertySource`), not mocked. Skip markers (`@Disabled`/`@Ignore`/`assume*`): 0.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (Java, source+test) | 403 |
| Files (source, excl. logs/dotfiles) | 15 |
| Dependencies (Maven) | 5 (web, jdbc, validation, sqlite-jdbc, starter-test) |
| Tests total | 7 |
| Tests effective | 7 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

Top 5 by severity (full list in `findings.jsonl`) — all info-level enhancements; no defects:

1. [info] Comprehensive JSON error mapping beyond spec (`GlobalExceptionHandler.java`)
2. [info] Author filter is case-insensitive substring match (`BookRepository.java:36`)
3. [info] Validation extends beyond required title/author (`BookRequest.java:9`)
4. [info] POST returns 201 with body but no Location header (`BookController.java:28`)

## Reproduce

```bash
cd "experiments/adrianco/experiment-116-muse-glimmer-15/rest-api-crud/runs/agent=hermes-local_language=java_model=llamacpp/Muse-Glimmer-1.5-30B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                    # stored mechanical scores (build/test/lint)
grep -cE "@Test" src/test/java/com/example/bookapi/BookApiIntegrationTest.java   # 7
grep -rnE "@Disabled|@Ignore|assumeTrue" src/test | wc -l                        # 0 skips
find src -name '*.java' | xargs wc -l | tail -1                                  # 403 LOC
# optional full re-run (slow, not required): mvn test
```
