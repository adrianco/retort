# Evaluation: rest-api-crud · agent=claude-code effort=low language=rust model=claude-haiku-5-5 prompt=neutral stack=none · rep 1

## Summary

- **Factors:** language=rust, model=claude-haiku-5-5, agent=claude-code, effort=low, prompt=neutral, stack=none
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 18 passed / 0 failed / 0 skipped (18 effective) — `test_coverage=1.0` from `scores.json`
- **Build:** pass (inferred from `test_coverage=1.0`; cargo test builds first)
- **Lint:** pass — `code_quality=0.8333` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 4 info)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `src/lib.rs:77` create_book → `src/db.rs:36` insert |
| R2 | GET /books lists all books | ✓ implemented | `src/lib.rs:64` list_books → `src/db.rs:61` list |
| R3 | GET /books ?author= filter | ✓ implemented | `src/lib.rs:68`; `src/db.rs:64` `author = ?1 COLLATE NOCASE` |
| R4 | GET /books/{id} single book (404 if absent) | ✓ implemented | `src/lib.rs:88` get_book, `ok_or(AppError::NotFound)` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `src/lib.rs:97` update_book → `src/db.rs:72` update |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `src/lib.rs:110` delete_book → `src/db.rs:84` delete |
| R7 | Data stored in SQLite | ✓ implemented | `src/db.rs` rusqlite; schema `src/db.rs:7` |
| R8 | JSON responses + appropriate status codes | ✓ implemented | `src/error.rs:36` IntoResponse (201/200/404/400/409/204/500) |
| R9 | Validation: title and author required | ✓ implemented | `src/book.rs:33` validate; `src/book.rs:70` required → 400 |
| R10 | GET /health health-check | ✓ implemented | `src/lib.rs:55` health → `{"status":"ok"}` |
| R11 | README with setup and run instructions | ✓ implemented | `README.md` (build/test/run, env vars, data model, endpoints) |
| R12 | At least 3 unit/integration tests | ✓ implemented | 13 `#[tokio::test]` in `tests/api.rs` + 6 unit tests in `src/book.rs` |

All 12 requirements satisfied. No partial or missing items.

## Build & Test

Not re-run — stored mechanical scores used per skill (step 2):

```text
scores.json: test_coverage=1.0  code_quality=0.8333  defect_rate=0.9377
             maintainability=0.9042  idiomatic=0.88  token_efficiency=0.0366
```

`test_coverage=1.0` ⇒ `cargo test` built the crate and all tests passed. 18 test
functions (13 integration via `tower::oneshot`, 6 validation unit tests). No
`#[ignore]`/disabled tests.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 726 (479 src + 247 tests) |
| Files (source) | 6 (.rs) |
| Dependencies | 5 runtime + 2 dev (Cargo.toml) |
| Tests total | 18 (13 integration + 6 unit; note: `book.rs` has 6 `#[test]`) |
| Tests effective | 18 |
| Skip ratio | 0% |
| Build duration | not measured (scores read from scores.json) |

## Findings

Top findings (full list in `findings.jsonl`) — all informational, no deductions:

1. [info] E1 — ISBN checksum validation + UNIQUE constraint (409) beyond spec
2. [info] E2 — Validation collects all errors into `details[]`
3. [info] E3 — 201 Created includes a `Location` header
4. [info] I1 — Persistence serialized through a single `Mutex<Store>` (fine for this task)

## Reproduce

```bash
cd "experiments/adrianco/experiment-102-metaharness-timebudget/rest-api-crud/runs/agent=claude-code_effort=low_language=rust_model=claude-haiku-5-5_prompt=neutral_stack=none/rep1"
cat scores.json                                   # stored mechanical scores (test_coverage=1.0)
cat ../../REQUIREMENTS.json                        # pinned 12-requirement checklist
grep -rE "#\[(tokio::)?test\]" . --include="*.rs" | wc -l   # 18 tests
grep -rE "#\[ignore\]" . --include="*.rs" | wc -l           # 0 skips
# Optional full re-run: cargo test
```
