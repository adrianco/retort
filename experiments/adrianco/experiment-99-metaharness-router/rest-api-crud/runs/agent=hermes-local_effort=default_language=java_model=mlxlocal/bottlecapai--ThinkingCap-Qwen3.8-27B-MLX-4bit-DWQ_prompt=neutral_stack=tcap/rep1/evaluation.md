# Evaluation: rest-api-crud · java / hermes-local / tcap · rep 1

## Summary

- **Factors:** language=java, model=mlxlocal/bottlecapai--ThinkingCap-Qwen3.8-27B-MLX-4bit-DWQ, agent=hermes-local, prompt=neutral, stack=tcap, effort=default
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list `REQUIREMENTS.json`, R1–R12)
- **Tests:** 26 passed / 0 failed / 0 skipped (26 effective)
- **Build:** pass — from `test_coverage=1.0`, `defect_rate=1.0` (scores.json)
- **Lint:** pass — `code_quality=1.0` (scores.json)
- **Architecture:** see `summary/index.md`
- **Findings:** 2 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 2 info)

Scores are read from `scores.json` (inline gate output); build/tests were NOT re-run.

## Requirements

Checklist is the pinned `rest-api-crud/REQUIREMENTS.json` (constant denominator = 12). The neutral prompt prescribes no methodology, so there are no additional `P*` requirements.

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `BookController.java:26-36` create → `BookRepository.java:31-46`; test `BookApiIntegrationTest.java:68 isCreated()` |
| R2 | GET /books lists all books | ✓ implemented | `BookController.java:38-44` → `findAll` (`BookRepository.java:48-50`); test list at `BookApiIntegrationTest.java:103-110` |
| R3 | GET /books ?author= filter | ✓ implemented | `BookController.java:40-43` branches to `findByAuthor` (`BookRepository.java:52-56`); test `BookApiIntegrationTest.java:123-126 param("author","Tolkien") hasSize(2)` |
| R4 | GET /books/{id} single book (404 if absent) | ✓ implemented | `BookController.java:46-51` ok/notFound; test `BookApiIntegrationTest.java:144,168 isNotFound()` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `BookController.java:53-64` → `BookRepository.java:69-75`; test `BookApiIntegrationTest.java:150-156` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `BookController.java:66-72` → `BookRepository.java:80-82`; test `BookApiIntegrationTest.java:191,197 isNotFound()` after delete |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `application.properties:1 jdbc:sqlite:books.db`, `schema.sql`, sqlite-jdbc in `pom.xml:33-37`; tests use real SQLite files (`BookApiIntegrationTest.java:34`) |
| R8 | JSON responses + appropriate status codes | ✓ implemented | 201/200/404/400/204 across `BookController.java`; `ApiExceptionHandler.java` for 400/500; tests assert `isCreated/isBadRequest/isNotFound` |
| R9 | Validation: title & author required | ✓ implemented | `BookController.java:74-83 validate()` → 400; tests `BookApiIntegrationTest.java:81,90 "author is required"`, blank title at :96 |
| R10 | GET /health health check | ✓ implemented | `BookController.java:21-24` returns `{"status":"ok"}`; test `BookApiIntegrationTest.java:57` |
| R11 | README with setup & run instructions | ✓ implemented | `README.md` — endpoints table, `mvn spring-boot:run`, `mvn test`, examples |
| R12 | ≥ 3 unit/integration tests | ✓ implemented | 3 suites / 26 tests (14 + 6 + 6); `test_coverage=1.0` |

## Build & Test

Not re-run — stored scores used per skill policy.

```text
scores.json
{"code_quality": 1.0, "test_coverage": 1.0, "defect_rate": 1.0,
 "maintainability": 0.9377906759400169, "idiomatic": 0.85,
 "token_efficiency": 0.011143831405803542}
```

```text
_agent_stdout.log (agent's own ad-hoc verification)
mvn clean test -> exit 0
BookApiIntegrationTest: 14 tests, 0 failures
BookRepositoryTest:     6 tests, 0 failures
ValidationTest:         6 tests, 0 failures
```

test_coverage=1.0 ⇒ build + all tests executed and passed.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (Java, source+test) | 582 |
| Files (excl. build artifacts) | 22 (12 tracked: 10 java/resources + pom.xml + README.md) |
| Dependencies (pom.xml) | 4 (web, jdbc, sqlite-jdbc, starter-test) |
| Tests total | 26 |
| Tests effective | 26 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |
| maintainability | 0.938 |
| idiomatic | 0.85 |

## Findings

Top findings (full list in `findings.jsonl`) — no defects; 2 info-level enhancements:

1. [info] Integration tests exercise a real throwaway SQLite file, not mocks (stronger-than-required R7 verification)
2. [info] JSON error envelope via `@RestControllerAdvice` beyond the spec (exceeds R8)

## Reproduce

```bash
cd "experiments/adrianco/experiment-99-metaharness-router/rest-api-crud/runs/agent=hermes-local_effort=default_language=java_model=mlxlocal/bottlecapai--ThinkingCap-Qwen3.8-27B-MLX-4bit-DWQ_prompt=neutral_stack=tcap/rep1"
cat scores.json                 # stored mechanical scores (no re-run)
grep -rc "@Test" src/test       # 14 + 6 + 6 = 26 tests
grep -rnE "@Disabled|@Ignore|assumeTrue|assumeFalse" src/test | wc -l   # 0 skips
# optional full re-run (slow; not required by skill): mvn test
```
