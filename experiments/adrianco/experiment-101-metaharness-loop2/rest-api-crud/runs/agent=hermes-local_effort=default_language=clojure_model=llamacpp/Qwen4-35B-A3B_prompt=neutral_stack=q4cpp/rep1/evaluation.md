# Evaluation: rest-api-crud · agent=hermes-local model=llamacpp/Qwen4-35B-A3B stack=q4cpp · rep 1

## Summary

- **Factors:** language=clojure, agent=hermes-local, model=llamacpp/Qwen4-35B-A3B, prompt=neutral, effort=default, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list `REQUIREMENTS.json`)
- **Tests:** 17 deftest / 100 assertions — all passed, 0 failed, 0 skipped (17 effective)
- **Build:** pass (test_coverage=1.0 from scores.json ⇒ build + all tests passed)
- **Lint:** pass — code_quality=0.95 from scores.json
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 4 info — all beyond-spec enhancements)

Stored scores (`scores.json`): test_coverage=1.0, code_quality=0.95, defect_rate=0.929, maintainability=0.993, idiomatic=0.90, token_efficiency=0.0027. Build/tests were **not** re-run — stored mechanical scores are authoritative per the skill.

## Requirements

Pinned checklist from `rest-api-crud/REQUIREMENTS.json` (fixed denominator = 12).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `core.clj:60` route → `handlers.clj:64 create-book` → `db.clj:73 insert-book!`; test `handlers_test.clj:42` |
| R2 | GET /books lists all books | ✓ implemented | `core.clj:59` → `handlers.clj:59 list-books` → `db.clj:51 fetch-books`; test `handlers_test.clj:102` |
| R3 | GET /books ?author= filter | ✓ implemented | `db.clj:56-64` case-insensitive substring; test `handlers_test.clj:119`, `db_test.clj:24` |
| R4 | GET /books/{id} single book (404 if absent) | ✓ implemented | `handlers.clj:74 get-book`; test `handlers_test.clj:142` (200/404/400) |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `handlers.clj:83 update-book` → `db.clj:87 update-book!`; test `handlers_test.clj:159` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `handlers.clj:95 delete-book` → `db.clj:98 delete-book!`; test `handlers_test.clj:198` |
| R7 | Data stored in SQLite | ✓ implemented | `db.clj:10-17` org.sqlite.JDBC spec; `deps.edn` org.xerial/sqlite-jdbc |
| R8 | JSON responses + appropriate status codes | ✓ implemented | `handlers.clj:11 json-response`; 201/200/204/400/404 throughout; 500 catch-all `core.clj:46` |
| R9 | Input validation: title & author required | ✓ implemented | `handlers.clj:27 validation-error` → 400; test `handlers_test.clj:67` |
| R10 | GET /health endpoint | ✓ implemented | `handlers.clj:22 health` → `{:status "ok"}`; test `handlers_test.clj:35` |
| R11 | README.md with setup/run instructions | ✓ implemented | `README.md` (stack, JDK reqs, `clj -M -m book-api.core`, env vars, examples) |
| R12 | ≥ 3 unit/integration tests | ✓ implemented | 17 deftest / 100 assertions across `db_test.clj` + `handlers_test.clj`; test_coverage=1.0 |

No partial, missing, or cannot-verify requirements.

## Build & Test

Build/tests were **not** re-run (per skill §2 — stored scores exist). Signal from `scores.json`:

```text
test_coverage = 1.0   ⇒ build succeeded + all tests passed
code_quality  = 0.95
defect_rate   = 0.929
```

Agent's own verification (from `_agent_stdout.log`), not re-executed here:

```text
clj -M:test → 17 tests, 100 assertions, 0 failures, exit 0
(exit 1 confirmed when a test is deliberately broken)
Real Jetty server exercised with curl: health, create (201+Location),
list, ?author= filter, get/put/delete, 404s, malformed JSON, wildcard-escape.
```

Skip detection: 0 skipped/disabled tests (grep for `^:skip`, `#_(deftest`, `(comment` → 0).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source + tests) | 627 |
| Files (src + test) | 7 |
| Dependencies (deps.edn) | 8 |
| Tests total (deftest) | 17 |
| Tests effective | 17 |
| Assertions (`is`) | 100 |
| Skip ratio | 0% |
| API calls (agent) | 56 (+1 aux) |
| Tokens (total) | 4,135,349 |

## Findings

No correctness, build, test, or requirement findings. All 4 recorded items are `info`-level enhancements beyond the spec (full list in `findings.jsonl`):

1. [info] LIKE wildcard escaping in author filter — `db.clj:46`
2. [info] Malformed/non-object JSON body → 400 — `core.clj:37`
3. [info] Catch-all JSON 404 and 500 handlers — `core.clj:46,64`
4. [info] Non-integer path id → 400 — `handlers.clj:53`

Minor, non-defect note (not filed): in `handlers_test.clj:212-215` the "DELETE non-numeric id" `testing` block is lexically nested inside the "DELETE unknown id" block (a stray paren). Both assertions still execute and pass — cosmetic labeling only, no behavioral impact.

## Reproduce

```bash
cd "experiments/adrianco/experiment-101-metaharness-loop2/rest-api-crud/runs/agent=hermes-local_effort=default_language=clojure_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                 # stored mechanical scores (do not re-run build/test)
cat ../../../../REQUIREMENTS.json  # pinned 12-requirement checklist
grep -rE "\(deftest" test/ | wc -l   # 17
# To actually run the suite (optional, not required by eval):
clj -M:test
```
