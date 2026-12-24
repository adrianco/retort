# Evaluation: effort=medium language=rust model=claude-opus-5-5 prompt=neutral · rep 1

## Summary

- **Factors:** language=rust, model=claude-opus-5-5, prompt=neutral, effort=medium
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list from `REQUIREMENTS.json`)
- **Tests:** 11 passed / 0 failed / 0 skipped (11 effective) — `test_coverage=1.0` (scores.json)
- **Build:** pass — not re-run; `test_coverage=1.0` ⇒ `cargo build`+`cargo test` succeeded (scores.json)
- **Lint:** pass — `code_quality=0.833` (scores.json)
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 2 info)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `src/lib.rs:245 create_book` → `Db::create` (INSERT, l.161); test `create_and_get_book` tests/api.rs:40 |
| R2 | GET /books lists all | ✓ implemented | `src/lib.rs:253 list_books` → `Db::list(None)`; test asserts len 3, tests/api.rs:92 |
| R3 | GET /books ?author= filter | ✓ implemented | `ListParams` l.219, `Db::list(Some)` WHERE author l.174; test tests/api.rs:96 (2 results) |
| R4 | GET /books/{id}, 404 | ✓ implemented | `get_book` l.261 → `Db::get` l.193, `ApiError::NotFound`; tests/api.rs:53,141 |
| R5 | PUT /books/{id} updates | ✓ implemented | `update_book` l.269 → `Db::update` l.203 (404 if 0 rows); test tests/api.rs:107 |
| R6 | DELETE /books/{id} | ✓ implemented | `delete_book` l.279 → `Db::delete` l.214 (204/404); test tests/api.rs:134 |
| R7 | SQLite / embedded DB | ✓ implemented | `rusqlite` bundled (Cargo.toml), real `books` table `src/lib.rs:142` |
| R8 | JSON + appropriate codes | ✓ implemented | 201/200/204/404/400/422 across handlers; `ApiError::into_response` l.92 |
| R9 | Validation: title+author required | ✓ implemented | `BookInput::validate` l.46 rejects blank title/author; test tests/api.rs:61. Returns 422 (see finding R9) |
| R10 | GET /health | ✓ implemented | `health` l.234 (SELECT 1 probe); test `health_check` tests/api.rs:32 |
| R11 | README with setup/run | ✓ implemented | README.md: Build & run (`cargo run`), Run tests, env vars, API, examples |
| R12 | ≥3 tests | ✓ implemented | 11 tests (3 unit `src/lib.rs:310+`, 8 integration `tests/api.rs`); `test_coverage=1.0` |

## Build & Test

Build/test were **not** re-run per the evaluate-run skill — stored scores are authoritative:

```text
scores.json: {"code_quality":0.833, "test_coverage":1.0, "defect_rate":1.0,
              "maintainability":0.620, "idiomatic":0.8, "token_efficiency":0.0406}
test_coverage=1.0 ⇒ cargo build succeeded AND all tests passed
```

Test inventory (static): 3 `#[test]` in `src/lib.rs` + 8 `#[tokio::test]` in `tests/api.rs` = 11. No `#[ignore]` / disabled tests found.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 508 (lib 342, main 11, tests 155) |
| Files (excl. target/.git) | 14 |
| Dependencies (Cargo.toml) | 5 prod (axum, tokio, rusqlite, serde, serde_json) + 2 dev |
| Tests total | 11 |
| Tests effective | 11 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

Top findings (full list in `findings.jsonl`):

1. [low] R9 — validation failures return 422, not the 400 the checklist's `how_to_verify` names (requirement still met; malformed JSON returns 400)
2. [info] enh — validation beyond spec: ISBN-10/13 and year range checks
3. [info] enh — clean library/binary split enables direct router testing

## Reproduce

```bash
cd "experiments/adrianco/experiment-123-claude56-fractional/rest-api-crud/runs/effort=medium_language=rust_model=claude-opus-5-5_prompt=neutral/rep1"
cat scores.json                 # authoritative build/test/lint scores
grep -rnE "#\[ignore\]" . --include="*.rs" | grep -v target   # skip detection (0)
# build/test NOT re-run per skill; to verify manually:
# cargo test
```
