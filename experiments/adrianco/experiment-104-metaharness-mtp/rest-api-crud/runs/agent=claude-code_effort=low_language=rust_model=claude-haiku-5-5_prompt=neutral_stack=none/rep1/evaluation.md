# Evaluation: agent=claude-code effort=low language=rust model=claude-haiku-5-5 prompt=neutral stack=none · rep 1

## Summary

- **Factors:** language=rust, agent=claude-code, model=claude-haiku-5-5, effort=low, prompt=neutral, stack=none
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing
- **Tests:** 16 total, 0 skipped (16 effective) — all passing (test_coverage=1.0 from scores.json)
- **Build:** pass (test_coverage=1.0 ⇒ build + tests ran; not re-run)
- **Lint:** pass — code_quality=0.833 from scores.json
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `src/lib.rs:90 create_book` → `src/db.rs:61 Store::create`; test `tests/api.rs:48 full_crud_lifecycle` |
| R2 | GET /books lists all books | ✓ implemented | `src/lib.rs:106 list_books` → `src/db.rs:83 Store::list`; test `tests/api.rs:94` |
| R3 | GET /books ?author= filter | ✓ implemented | `src/lib.rs:102 ListQuery.author`, `src/db.rs:85` WHERE author COLLATE NOCASE; test `tests/api.rs:98` |
| R4 | GET /books/{id} single book (404) | ✓ implemented | `src/lib.rs:115 get_book` → `ok_or(NotFound)`; test `tests/api.rs:81` expects 404 |
| R5 | PUT /books/{id} updates | ✓ implemented | `src/lib.rs:123 update_book` → `src/db.rs:91 Store::update`; test `tests/api.rs:67` |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `src/lib.rs:135 delete_book` → `src/db.rs:102 Store::delete` (204); test `tests/api.rs:78` |
| R7 | Data in SQLite / embedded DB | ✓ implemented | `src/db.rs` rusqlite Connection, bundled; schema `src/db.rs:34` |
| R8 | JSON responses + correct status codes | ✓ implemented | `ApiError::into_response` `src/lib.rs:45` (400/404/409/500); 201 on create `src/lib.rs:98` |
| R9 | Validation: title & author required | ✓ implemented | `src/book.rs:40 required(...)`; test `tests/api.rs:110 create_rejects_missing_required_fields` |
| R10 | GET /health | ✓ implemented | `src/lib.rs:86 health` returns `{"status":"ok"}`; test `tests/api.rs:41` |
| R11 | README with setup/run | ✓ implemented | `README.md` — Setup/Run/Test/API sections present |
| R12 | ≥3 unit/integration tests | ✓ implemented | 16 tests (book.rs 5, db.rs 3, api.rs 8); test_coverage=1.0 |

No requirements partial or missing. Enhancements beyond spec (not deductions): ISBN
ISBN-10/13 structural validation, duplicate-ISBN 409, all-at-once validation errors.

## Build & Test

Build and tests were **not re-run** — stored mechanical scores from `scores.json`
stand in per the evaluate-run skill:

```text
scores.json: test_coverage=1.0  defect_rate=1.0  code_quality=0.833
             maintainability=0.806  idiomatic=0.88  token_efficiency=0.083
```

test_coverage=1.0 ⇒ `cargo test` built the crate and all tests passed.
16 `#[test]`/`#[tokio::test]` functions; `grep` for `#[ignore]` found 0.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source + tests) | 650 |
| Files (source) | 5 |
| Dependencies | 6 (axum, rusqlite, serde, serde_json, tokio; +tower dev) |
| Tests total | 16 |
| Tests effective | 16 |
| Skip ratio | 0% |
| Build duration | not re-run (scores from scores.json) |

## Findings

Top findings (full list in `findings.jsonl`) — all informational:

1. [info] ISBN structural validation and normalisation beyond spec
2. [info] Duplicate-ISBN conflict handling (HTTP 409)
3. [info] Validation reports all errors at once

No critical/high/medium/low findings. At `min_severity=high`, zero findings qualify.

## Reproduce

```bash
cd "experiments/adrianco/experiment-104-metaharness-mtp/rest-api-crud/runs/agent=claude-code_effort=low_language=rust_model=claude-haiku-5-5_prompt=neutral_stack=none/rep1"
cat scores.json                       # stored mechanical scores (build/test/lint)
grep -rnE "#\[ignore\]" . --include="*.rs" | grep -v /target/   # skip detection (0)
grep -rhE '#\[(tokio::)?test\]' src tests | wc -l               # 16 tests
# Optional full re-run (slow; not required — scores.json is authoritative):
# cargo test
```
