# Evaluation: rest-api-crud · agent=codex effort=low language=java model=gpt-6.3-astra prompt=neutral · rep 1

## Summary

- **Factors:** language=java, model=gpt-6.3-astra, agent=codex, effort=low, prompt=neutral, framework=unknown
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 4 passed / 0 failed / 0 skipped (4 effective)
- **Build:** pass — `mvn package` BUILD SUCCESS (verify.log, 1.96s)
- **Lint:** pass — code_quality=0.9556 from scores.json (no linter warnings surfaced)
- **Architecture:** see `summary/index.md`
- **Findings:** 0 items in `findings.jsonl`

Mechanical scores (`scores.json`): test_coverage=1.0, defect_rate=1.0, code_quality=0.9556, maintainability=0.3698, idiomatic=0.72, token_efficiency=0.0091. test_coverage=1.0 ⇒ build + all tests passed.

The prompt factor is `neutral`; the neutral prompt adds no extra checkable instructions beyond TASK.md, so there are no `P*` requirements. The pinned 12-item `REQUIREMENTS.json` is the complete checklist.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `Books.java:58` `create()` binds `Input`, INSERTs 4 fields, returns 201 + Location |
| R2 | GET /books lists all books | ✓ implemented | `Books.java:45` `list()` returns `List<Book>`; test `filter` asserts length 2 |
| R3 | GET /books supports ?author= filter | ✓ implemented | `Books.java:46-48` branches on `author` param; test `filter` asserts filtered length 1 |
| R4 | GET /books/{id} returns a single book (404 if absent) | ✓ implemented | `Books.java:52` `get()` → `orElseThrow(Missing)`; test `lifecycle` asserts 200 then 404 |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `Books.java:71` `replace()` UPDATE, 404 if count==0; test `lifecycle` asserts updated title |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `Books.java:79` `delete()` returns 204, 404 if count==0; test `lifecycle` |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | H2 file DB `jdbc:h2:file:./books` (`Books.java:19`), CREATE TABLE `Books.java:31`; embedded-DB equivalent per spec |
| R8 | JSON responses with appropriate status codes | ✓ implemented | `ResponseEntity.created` 201, 404/400/204 handlers; records serialized to JSON |
| R9 | Input validation: title and author required | ✓ implemented | `@NotBlank` on `Input` (`Books.java:23`), `@Valid`, 400 handler `Books.java:92`; test `validation` |
| R10 | GET /health health check | ✓ implemented | `Books.java:39` `health()` runs `SELECT 1`, returns `{status:UP}`; test `health` |
| R11 | README.md with setup and run instructions | ✓ implemented | `README.md` — JDK 17/Maven, `mvn package`, run jar, curl examples |
| R12 | At least 3 unit/integration tests | ✓ implemented | 4 `@Test` methods in `BooksTest.java`; test_coverage=1.0 |

## Build & Test

```text
mvn package   (verify.log)
--- compiler:3.14.1:compile — Compiling 1 source file with javac [release 17]
--- surefire:3.5.6:test — Running collection.BooksTest
Tests run: 4, Failures: 0, Errors: 0, Skipped: 0, Time elapsed: 0.797 s
BUILD SUCCESS (Total time: 1.960 s)
```

Build/test not re-run; stored test_coverage=1.0 / defect_rate=1.0 confirm build + all tests passed (per skill: read stored scores, don't re-run).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (Books.java) | 96 |
| Lines of code (BooksTest.java) | 58 |
| Files (source) | 4 (Books.java, BooksTest.java, pom.xml, README.md) |
| Dependencies | 5 Maven deps (web, jdbc, validation, test, h2) |
| Tests total | 4 |
| Tests effective | 4 |
| Skip ratio | 0% |
| Build duration | 1.96s (verify.log) |

## Findings

None. All 12 pinned requirements are implemented and tested, the build and all 4 tests pass with no skips, and no lint/security issues surfaced. `findings.jsonl` is empty.

Note (not a deduction): `maintainability=0.3698` is low, reflecting the extremely compact single-file style (dense one-liners, 96-line service) rather than any functional defect.

## Reproduce

```bash
cd "experiments/adrianco/experiment-115-gpt63-astra/rest-api-crud/runs/agent=codex_effort=low_language=java_model=gpt-6.3-astra_prompt=neutral/rep1"
cat scores.json            # stored mechanical scores (test_coverage=1.0, defect_rate=1.0)
cat verify.log             # mvn package: BUILD SUCCESS, Tests run: 4, Skipped: 0
# To re-verify from scratch (optional; skill says prefer stored scores):
#   mvn package
```
