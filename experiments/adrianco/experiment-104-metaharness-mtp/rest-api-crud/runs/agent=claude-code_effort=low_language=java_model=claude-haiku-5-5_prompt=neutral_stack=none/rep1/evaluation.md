# Evaluation: agent=claude-code effort=low language=java model=claude-haiku-5-5 prompt=neutral stack=none · rep 1

## Summary

- **Factors:** language=java, model=claude-haiku-5-5, agent=claude-code, effort=low, prompt=neutral, stack=none
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list `REQUIREMENTS.json`)
- **Tests:** 15 passed / 0 failed / 0 skipped (15 effective) — from `test_coverage=1.0`
- **Build:** pass (not re-run; `test_coverage=1.0`, `defect_rate=1.0` from `scores.json`)
- **Lint:** pass (`code_quality=1.0` from `scores.json`)
- **Architecture:** `run-summary` skill unavailable — summary not generated; see Architecture note below
- **Findings:** 2 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 2 info)

## Requirements

Pinned checklist from `rest-api-crud/REQUIREMENTS.json` (constant denominator = 12).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `BookServer.java:106` `createBook` → `BookRepository.java:40` `create` (INSERT w/ 4 cols); test `BookApiTest.java:62` |
| R2 | GET /books lists all books | ✓ implemented | `BookServer.java:90` `listBooks` → `BookRepository.java:64` `findAll`; test `BookApiTest.java:83` |
| R3 | GET /books supports ?author= filter | ✓ implemented | `BookServer.java:91` `queryParam` + `BookRepository.java:66-68` `WHERE author = ? COLLATE NOCASE`; tests `BookApiTest.java:92`, `BookRepositoryTest.java:46` |
| R4 | GET /books/{id} single book (404 if absent) | ✓ implemented | `BookServer.java:112` `getBook` → `orElseThrow(404)`; tests `BookApiTest.java:68`, `:114` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `BookServer.java:118` `updateBook` → `BookRepository.java:85` `update` (404 if no row); test `BookApiTest.java:72` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `BookServer.java:127` `deleteBook` → `BookRepository.java:95` `delete` (204/404); test `BookApiTest.java:78` |
| R7 | Data stored in SQLite | ✓ implemented | `BookRepository.java:26-38` `jdbc:sqlite:` + `CREATE TABLE books`; `pom.xml` `sqlite-jdbc 3.46.1.0` |
| R8 | JSON responses + appropriate HTTP status codes | ✓ implemented | `BookServer.java:180` `toJson`, status 201/200/204/400/404/405/413/500 across `route`/`send`; Content-Type set `:191` |
| R9 | Input validation: title & author required | ✓ implemented | `BookValidator.java:32-33` required non-blank; test `BookApiTest.java:99` asserts 400 + messages |
| R10 | GET /health health check | ✓ implemented | `BookServer.java:56-60` → `BookRepository.java:103` `ping`; test `BookApiTest.java:54` |
| R11 | README with setup and run instructions | ✓ implemented | `README.md` — prerequisites, build/test, run, env vars, data model |
| R12 | At least 3 unit/integration tests | ✓ implemented | 15 `@Test` across 3 files; `test_coverage=1.0` |

No requirement was scored on a stub; each cites a concrete call path and a test.

## Build & Test

Not re-run per skill Step 2 — stored mechanical scores stand in for the toolchain.

```text
source: scores.json
test_coverage = 1.0   # build + all tests passed (test gate)
defect_rate   = 1.0   # build + test succeeded
code_quality  = 1.0   # lint/quality
```

Test inventory (grepped, no skips):

```text
@Test count: 15   (BookApiTest=7, BookRepositoryTest=5, JsonTest=3)
@Disabled/assumeTrue/@Ignore: 0
effective tests = 15 + 0 failed = 15
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (main, source only) | 691 |
| Lines of code (test) | 256 |
| Files (excl. target/.git) | 20 |
| Dependencies (runtime+test) | 2 (sqlite-jdbc, junit-jupiter) |
| Tests total | 15 |
| Tests effective | 15 |
| Skip ratio | 0% |
| Build duration | not measured (scores reused) |

## Findings

No correctness, build, test, or requirement findings. Only two info-level notes
(full list in `findings.jsonl`):

1. [info] Hand-rolled JSON parser/serializer (`Json.java`) instead of a library — keeps deps minimal; nested bodies intentionally rejected.
2. [info] Robustness beyond spec — 405 method-not-allowed, 413 body-size cap, 400 on blank `?author=` — each test-covered.

## Architecture

`run-summary` skill is not available in this environment, so `summary/` was not
generated. Shape by inspection: a single-package layered design —
`Main` (bootstrap/env) → `BookServer` (JDK `com.sun.net.httpserver` routing +
JSON responses) → `BookRepository` (synchronized SQLite DAO) over a `Book` record,
with `Json` (minimal parser/serializer) and `BookValidator` (400-with-field-list)
as support. No web framework; stdlib HTTP server only.

## Reproduce

```bash
cd "experiments/adrianco/experiment-104-metaharness-mtp/rest-api-crud/runs/agent=claude-code_effort=low_language=java_model=claude-haiku-5-5_prompt=neutral_stack=none/rep1"
cat scores.json                                   # stored mechanical scores (build/test/lint)
cat ../../REQUIREMENTS.json                        # pinned 12-item checklist
grep -rEn "@Test" src/test | wc -l                 # 15
grep -rEn "@Disabled|assumeTrue|@Ignore" src/test  # 0 skips
# Optional full re-run (slow, not required): mvn test
```
