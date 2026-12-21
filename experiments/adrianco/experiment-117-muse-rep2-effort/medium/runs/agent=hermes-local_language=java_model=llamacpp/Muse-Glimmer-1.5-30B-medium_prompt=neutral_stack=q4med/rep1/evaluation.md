# Evaluation: java · hermes-local · Muse-Glimmer-1.5-30B-medium · q4med · rep 1

## Summary

- **Factors:** language=java, agent=hermes-local, model=llamacpp/Muse-Glimmer-1.5-30B-medium, prompt=neutral, stack=q4med
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`, R1–R12)
- **Tests:** 12 passed / 0 failed / 0 skipped (12 effective) — `test_coverage=1.0` from `scores.json`
- **Build:** pass — not re-run (mechanical scores read from `scores.json`)
- **Lint:** pass — `code_quality=1.0` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info — all enhancements)

The neutral `prompt` factor imposes no extra checkable constraints beyond "include tests" (covered by R12), so there are no `P*` requirements.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `BookApiServer.createBook:115` → `BookStore.create:67`; `BookApiIntegrationTest.createThenGetById` |
| R2 | GET /books lists all | ✓ implemented | `BookApiServer.listBooks:128` → `BookStore.list:87`; `listAllAndFilterByAuthor` |
| R3 | GET /books ?author= filter | ✓ implemented | `queryParams` author → `BookStore.list:87` LIKE (case-insensitive, escaped); `listAllAndFilterByAuthor` |
| R4 | GET /books/{id}, 404 if absent | ✓ implemented | `BookApiServer.getBook:133`; `getMissingBookReturns404` |
| R5 | PUT /books/{id} updates | ✓ implemented | `BookApiServer.updateBook:142` → `BookStore.update:124`; `updateBook` |
| R6 | DELETE /books/{id} | ✓ implemented | `BookApiServer.deleteBook:158` → `BookStore.delete:142`; `deleteBook` (204 then 404) |
| R7 | Data stored in SQLite | ✓ implemented | `BookStore:33` `jdbc:sqlite:` + Xerial dep; `crudRoundTripPersistsToSQLiteFile` reopens the file |
| R8 | JSON + appropriate status codes | ✓ implemented | `sendJson:236`; 201/200/204/400/404/405 across handlers; `unknownRouteAndWrongMethod` |
| R9 | Validation: title & author required | ✓ implemented | `parseBookInput:185-190`; `createWithoutTitleOrAuthorIsRejected` (400, incl. blank) |
| R10 | GET /health | ✓ implemented | `BookApiServer.route:72`; `healthReturnsOk` |
| R11 | README with setup/run | ✓ implemented | `README.md` — build/run, env config, curl examples |
| R12 | ≥3 unit/integration tests | ✓ implemented | 12 `@Test` methods, 0 skips; `test_coverage=1.0` |

## Build & Test

Mechanical scores read from `scores.json` (not re-run, per skill — JVM builds are the slow path):

```text
scores.json: test_coverage=1.0  code_quality=1.0  defect_rate=1.0
             maintainability=0.773  idiomatic=0.8  token_efficiency=0.0156
```

Agent's own `mvn clean test` run (per `_agent_stdout.log`): 12 tests, 0 failures/errors — 10 live-server HTTP integration tests + 2 store tests; jar also smoke-tested end-to-end. `test_coverage=1.0` confirms build + all tests executed and passed.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only, .java) | 693 (467 main / 226 test) |
| Files (excl. build artifacts) | 19 |
| Dependencies (pom `<artifactId>`) | 8 |
| Tests total | 12 |
| Tests effective | 12 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

All 3 findings are `info`-level enhancements beyond spec (full list in `findings.jsonl`):

1. [info] Author filter escapes SQL LIKE wildcards (`BookStore.java:97`, tested)
2. [info] NULL-safe `year` column mapping; a Xerial NULL bug was found and fixed during the run (`BookStore.java:57`)
3. [info] 12 tests (10 live-server HTTP integration) vs. the 3-test minimum, 0 skips

No deficiencies: no missing/partial requirements, no build/test/lint failures, no skipped or disabled tests.

## Reproduce

```bash
cd "experiments/adrianco/experiment-117-muse-rep2-effort/medium/runs/agent=hermes-local_language=java_model=llamacpp/Muse-Glimmer-1.5-30B-medium_prompt=neutral_stack=q4med/rep1"
cat scores.json                     # mechanical scores (build/test/lint already computed)
grep -rE "@Test" src/test | wc -l   # 12
grep -rE "@Disabled|@Ignore|assumeTrue|assumeFalse" src/test | wc -l   # 0
# optional full re-run (slow JVM path): mvn clean test
```
