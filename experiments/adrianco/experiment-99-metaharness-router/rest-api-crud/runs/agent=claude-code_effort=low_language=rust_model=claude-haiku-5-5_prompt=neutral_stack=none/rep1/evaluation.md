# Evaluation: rest-api-crud (agent=claude-code effort=low language=rust model=claude-haiku-5-5 prompt=neutral stack=none) · rep 1

## Summary

- **Factors:** language=rust, model=claude-haiku-5-5, agent=claude-code, prompt=neutral, effort=low, stack=none
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned REQUIREMENTS.json)
- **Tests:** 6 passed / 0 failed / 0 skipped (6 effective) — from `test_coverage=1.0`
- **Build:** pass — from `scores.json` (`test_coverage=1.0` ⇒ build + all tests passed); not re-run
- **Lint:** pass — `code_quality=0.83` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 4 info)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `lib.rs:101 create_book` → `db.rs:53 insert`; test `create_and_get_book_round_trip` |
| R2 | GET /books lists all | ✓ implemented | `lib.rs:110 list_books` → `db.rs:76 list`; test `list_supports_author_filter` |
| R3 | GET /books ?author= filter | ✓ implemented | `lib.rs:114-119` passes author to `db.rs:79` `WHERE author = ?1 COLLATE NOCASE`; test asserts filtered titles |
| R4 | GET /books/{id} single (404) | ✓ implemented | `lib.rs:122 get_book` → `db.rs:68 get`; `.ok_or(ApiError::NotFound)`; test asserts 404 for id 9999 |
| R5 | PUT /books/{id} updates | ✓ implemented | `lib.rs:130 update_book` → `db.rs:99 update`; test `update_and_delete_book` |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `lib.rs:140 delete_book` → `db.rs:117 delete` → 204; test asserts 204 then 404 |
| R7 | Data stored in SQLite | ✓ implemented | `db.rs:6 rusqlite`, `Cargo.toml` `rusqlite` bundled; `SCHEMA` creates `books` table |
| R8 | JSON responses + status codes | ✓ implemented | `ApiError::into_response` (lib.rs:58) maps 400/422/404/500; handlers return `Json`, 201/200/204 |
| R9 | Validation: title & author required | ✓ implemented | `model.rs:45-46 required(...)`; rejects blank; test asserts "title is required"/"author is required". Rejection uses 422, not 400 (info finding) |
| R10 | GET /health | ✓ implemented | `lib.rs:91 health` → `db.rs:49 ping`; test `health_endpoint_reports_ok` asserts 200 `{"status":"ok"}` |
| R11 | README with setup/run | ✓ implemented | `README.md` has Requirements/Setup/Run/Test/curl examples/error table |
| R12 | ≥3 unit/integration tests | ✓ implemented | `tests/api.rs` has 6 `#[tokio::test]`; `test_coverage=1.0` |

## Build & Test

Build and tests were **not re-run** — scores were read from `scores.json` (inline gate output), per the evaluate-run skill:

```text
scores.json: {"test_coverage": 1.0, "code_quality": 0.833, "defect_rate": 0.926,
              "maintainability": 0.847, "idiomatic": 0.88, "token_efficiency": 0.043}
```

`test_coverage=1.0` ⇒ `cargo test` built the crate and all 6 integration tests passed; `defect_rate=0.926` corroborates a clean build+test. No `#[ignore]` found (0 skipped).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 439 (main 20, lib 150, db 133, model 136) |
| Test LOC | 176 |
| Files (excl. target/.git) | 17 |
| Dependencies (Cargo.toml) | 5 runtime (axum, rusqlite, serde, serde_json, tokio) + 2 dev |
| Tests total | 6 |
| Tests effective | 6 |
| Skip ratio | 0% |
| Build duration | not re-run (read from scores.json) |

## Findings

Top findings (full list in `findings.jsonl`) — all informational:

1. [info] R9 validation rejects with 422 where REQUIREMENTS.json how_to_verify names 400 (semantically valid; malformed JSON still 400)
2. [info] Enhancement: ISBN-10/13 checksum validation beyond spec
3. [info] Enhancement: year range (1–9999) validation beyond spec
4. [info] Observation: synchronous Mutex-guarded SQLite inside async handlers (fine at this scale)

## Reproduce

```bash
cd "experiments/adrianco/experiment-99-metaharness-router/rest-api-crud/runs/agent=claude-code_effort=low_language=rust_model=claude-haiku-5-5_prompt=neutral_stack=none/rep1"
cat scores.json                                  # build/test/lint scores (not re-run)
grep -rE "#\[ignore\]" . --include="*.rs" | wc -l  # 0 skipped
grep -rE "#\[(tokio::)?test\]" . --include="*.rs" | wc -l  # 6 tests
# (optional) re-run toolchain: cargo test
```
