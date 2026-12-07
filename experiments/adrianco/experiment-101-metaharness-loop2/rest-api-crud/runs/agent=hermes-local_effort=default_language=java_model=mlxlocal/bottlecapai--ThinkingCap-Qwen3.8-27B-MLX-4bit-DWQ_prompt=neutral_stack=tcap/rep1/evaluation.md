# Evaluation: java · hermes-local · tcap · rep 1

## Summary

- **Factors:** language=java, agent=hermes-local, model=mlxlocal/bottlecapai--ThinkingCap-Qwen3.8-27B-MLX-4bit-DWQ, prompt=neutral, stack=tcap, effort=default
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing
- **Tests:** 25 passed / 0 failed / 0 skipped (25 effective) — from `test_coverage=1.0`
- **Build:** pass — scored by retort (`test_coverage=1.0` builds + runs tests)
- **Lint:** pass — `code_quality=1.0` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info)

Stored scores (`scores.json`): code_quality=1.0, test_coverage=1.0, defect_rate=1.0, maintainability=0.957, idiomatic=0.72, token_efficiency=0.0144.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `BookController.java:28 create`, `BookService.java:22 create`, `JdbcBookRepository.java:35 insert` |
| R2 | GET /books lists all books | ✓ implemented | `BookController.java:37 list`, `JdbcBookRepository.java:60 findAll` |
| R3 | GET /books ?author= filter | ✓ implemented | `BookService.java:33 findAll`, `JdbcBookRepository.java:65 findByAuthor`; test `listBooksFiltersByAuthor:143` |
| R4 | GET /books/{id} single book (404 if absent) | ✓ implemented | `BookController.java:42 get`, `BookService.java:40 findById` throws `BookNotFoundException`; test `getUnknownBookReturns404` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `BookController.java:47 update`, `BookService.java:46 update`, `JdbcBookRepository.java:75 update` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `BookController.java:53 delete`, `JdbcBookRepository.java:82 delete`; test `deleteBookRemovesIt` |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `application.properties:4 jdbc:sqlite:books.db`, `schema.sql`, `JdbcBookRepository` (not in-memory) |
| R8 | JSON responses with appropriate HTTP codes | ✓ implemented | `BookController` (201/200/204), `GlobalExceptionHandler.java` (400/404 JSON) |
| R9 | Validation: title and author required | ✓ implemented | `BookService.java:67 validate`; tests `createBookWithoutTitleReturns400`, `createBookWithoutAuthorReturns400` |
| R10 | GET /health health-check | ✓ implemented | `HealthController.java:16 health` returns `{"status":"ok"}`; test `healthCheckReturnsOk` |
| R11 | README with setup and run instructions | ✓ implemented | `README.md` — Run, Run tests, Endpoints sections |
| R12 | At least 3 unit/integration tests | ✓ implemented | 25 tests (16 integration + 9 unit); `test_coverage=1.0` |

No `partial`, `missing`, or `cannot-verify` requirements.

## Build & Test

Build and tests were not re-run — stored scores from retort scoring are authoritative:

```text
scores.json: test_coverage=1.0  (Maven build + `mvn test` passed, all tests ran)
scores.json: code_quality=1.0   (lint/quality)
scores.json: defect_rate=1.0    (build+test succeeded)
```

Test inventory (static): `BookApiIntegrationTest` 16 @Test (full-stack MockMvc against a temporary SQLite DB), `BookServiceTest` 9 @Test (mocked repository). No `@Disabled`/`@Ignore`/`assumeTrue` markers found.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (main, source only) | 374 |
| Lines of code (test) | 397 |
| Files (source, excl. build artifacts & logs) | 22 |
| Dependencies (pom.xml) | 4 (spring-boot-starter-web, -jdbc, sqlite-jdbc, -starter-test) |
| Tests total | 25 |
| Tests effective | 25 |
| Skip ratio | 0% |
| Build | pass (scored) |

## Findings

Top findings by severity (full list in `findings.jsonl`):

1. [info] Error handling beyond spec: malformed JSON and non-numeric path IDs mapped to 400
2. [info] Author filter is case-insensitive
3. [info] 25 tests supplied (16 integration + 9 unit) vs the 3-test minimum

No defects, requirement gaps, build/test failures, or skipped tests.

## Reproduce

```bash
cd "experiments/adrianco/experiment-101-metaharness-loop2/rest-api-crud/runs/agent=hermes-local_effort=default_language=java_model=mlxlocal/bottlecapai--ThinkingCap-Qwen3.8-27B-MLX-4bit-DWQ_prompt=neutral_stack=tcap/rep1"
cat scores.json            # stored mechanical scores (build/test/lint); do not re-run
cat ../../../../REQUIREMENTS.json   # pinned 12-requirement checklist
grep -rc "@Test" src/test  # test counts
grep -rEn "@Disabled|@Ignore|assumeTrue" src/test   # skip check (none)
```
