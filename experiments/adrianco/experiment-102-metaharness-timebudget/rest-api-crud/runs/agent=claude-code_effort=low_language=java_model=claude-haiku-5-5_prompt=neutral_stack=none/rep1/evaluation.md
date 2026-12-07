# Evaluation: agent=claude-code effort=low language=java model=claude-haiku-5-5 prompt=neutral stack=none · rep 1

## Summary

- **Factors:** language=java, model=claude-haiku-5-5, agent=claude-code, effort=low, prompt=neutral, stack=none
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list `REQUIREMENTS.json`)
- **Tests:** 18 passed / 0 failed / 0 skipped (18 effective)
- **Build:** pass — from `test_coverage=1.0` / `defect_rate=1.0` in `scores.json` (toolchain not re-run)
- **Lint:** pass — `code_quality=1.0` in `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 4 info — all enhancements)

Mechanical scores (from `scores.json`, not re-run per the skill): `code_quality=1.0`,
`test_coverage=1.0`, `defect_rate=1.0`, `maintainability=0.787`, `idiomatic=0.82`,
`token_efficiency=0.0279`.

## Requirements

Pinned checklist from `rest-api-crud/REQUIREMENTS.json` (constant denominator = 12).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `BookApiServer.java:125 createBook` → `BookRepository.java:42 create`; `BookApiServerTest.createThenFetchBookRoundTrips` |
| R2 | GET /books lists all | ✓ implemented | `BookApiServer.java:113 listBooks` → `BookRepository.java:72 findAll` |
| R3 | GET /books ?author= filter | ✓ implemented | `BookApiServer.java:114 queryParam("author")`; `BookRepository.java:74-76 WHERE author COLLATE NOCASE`; `listFiltersByAuthorCaseInsensitively` |
| R4 | GET /books/{id} single (404) | ✓ implemented | `BookApiServer.java:132 getBook` returns 404 when empty; `unknownIdsReturnNotFoundAndBadIdsReturnBadRequest` |
| R5 | PUT /books/{id} updates | ✓ implemented | `BookApiServer.java:141 updateBook` → `BookRepository.java:95 update`; `updateReplacesFieldsAndDeleteRemovesBook` |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `BookApiServer.java:151 deleteBook` (204) → `BookRepository.java:110 delete` |
| R7 | SQLite / embedded DB | ✓ implemented | `BookRepository.java:24-40` JDBC `jdbc:sqlite:`; `pom.xml` `sqlite-jdbc` dependency |
| R8 | JSON responses + status codes | ✓ implemented | `BookApiServer.java:252 send` sets JSON; 201/200/204/400/404/405/500 across dispatch |
| R9 | Validation: title+author required | ✓ implemented | `BookValidator.java:39-40 requiredText`; `createRejectsMissingRequiredFieldsWithBadRequest`, `blankTitleIsRejected` |
| R10 | GET /health | ✓ implemented | `BookApiServer.java:65,104 health` (200/503); `healthReportsUp` |
| R11 | README with setup/run | ✓ implemented | `README.md` — prerequisites, build/test, run, config, endpoint docs |
| R12 | ≥ 3 tests | ✓ implemented | 18 `@Test` methods across 3 test classes; `test_coverage=1.0` |

## Build & Test

Not re-run — stored mechanical scores stand in per the evaluate-run skill (step 2).

```text
scores.json: test_coverage=1.0  defect_rate=1.0  code_quality=1.0
=> build compiled and all 18 tests passed; lint/quality clean.
```

```text
@Test methods: 18  (BookRepositoryTest 5, BookValidatorTest 4, BookApiServerTest 9)
disabled/ignored/assume: 0
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (main, source only) | 595 |
| Lines of code (test) | 284 |
| Files (excl. build artifacts) | 19 |
| Dependencies (pom artifactId count) | 7 |
| Tests total | 18 |
| Tests effective | 18 |
| Skip ratio | 0% |
| maintainability | 0.787 |
| idiomatic | 0.82 |

## Findings

All 4 findings are `info`-level enhancements beyond the spec — no deductions:

1. [info] ISBN-10/13 format validation beyond spec — `BookValidator.java:86-101`
2. [info] Year range validation (1..next year) — `BookValidator.java:68-84`
3. [info] Health check verifies DB connectivity (503 when down) — `BookApiServer.java:104-111`
4. [info] Author filter case-insensitive; blank filter → 400 — `BookRepository.java:75`, `BookApiServer.java:115-117`

## Reproduce

```bash
cd "runs/agent=claude-code_effort=low_language=java_model=claude-haiku-5-5_prompt=neutral_stack=none/rep1"
cat scores.json                                   # stored mechanical scores (not re-run)
cat ../../REQUIREMENTS.json                        # pinned 12-requirement checklist
grep -rh "@Test" src/test/java | wc -l            # 18 tests
grep -rnE "@Disabled|@Ignore|assumeTrue" src/test  # 0 skips
# optional full re-run (slow, JVM): mvn test
```
