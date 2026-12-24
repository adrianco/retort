# Evaluation: effort=medium_language=rust_model=claude-sonnet-5-5_prompt=neutral · rep 1

## Summary

- **Factors:** language=rust, model=claude-sonnet-5-5, prompt=neutral, effort=medium
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 4 passed / 0 failed / 0 skipped (4 effective) — from `test_coverage=1.0`
- **Build:** pass — not re-run (`test_coverage=1.0`, `defect_rate=1.0` from `scores.json`)
- **Lint:** pass — `code_quality=0.8333` from `scores.json`
- **Architecture:** `run-summary` skill unavailable; codebase is small (axum router in `src/lib.rs`, binary entrypoint in `src/main.rs`, integration tests in `tests/api.rs`)
- **Findings:** 2 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 1 info)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates book (title,author,year,isbn) | ✓ implemented | `src/lib.rs:91` `create` INSERTs all four fields; test `crud_flow` `tests/api.rs:30` |
| R2 | GET /books lists all | ✓ implemented | `src/lib.rs:103` `list`; test `list_and_filter` `tests/api.rs:64` |
| R3 | GET /books ?author= filter | ✓ implemented | `src/lib.rs:106` `WHERE (?1 IS NULL OR author=?1)`; test `tests/api.rs:66` |
| R4 | GET /books/{id} single (404 if absent) | ✓ implemented | `src/lib.rs:116` `get_one` → 404; test `tests/api.rs:33,39` |
| R5 | PUT /books/{id} updates | ✓ implemented | `src/lib.rs:121` `update` (404 if n==0); test `tests/api.rs:35` |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `src/lib.rs:136` `remove` → 204/404; test `tests/api.rs:37,41` |
| R7 | SQLite / embedded DB | ✓ implemented | `src/lib.rs:37` rusqlite `Connection::open`, bundled feature in `Cargo.toml` |
| R8 | JSON responses + appropriate codes | ✓ implemented | 201/200/404/204 and 422 JSON bodies throughout `src/lib.rs`; see info finding on 422 vs 400 |
| R9 | Validation: title & author required | ✓ implemented | `src/lib.rs:69` `validate` rejects empty/whitespace; test `validation` `tests/api.rs:46` |
| R10 | GET /health | ✓ implemented | `src/lib.rs:54` returns `{"status":"ok"}`; test `health` `tests/api.rs:21` |
| R11 | README with setup/run instructions | ✓ implemented | `README.md` — Run/Test/Endpoints sections |
| R12 | ≥3 unit/integration tests | ✓ implemented | 4 `#[tokio::test]` fns in `tests/api.rs`; `test_coverage=1.0` |

## Build & Test

Not re-run — stored scores used per skill policy:

```text
scores.json: test_coverage=1.0  defect_rate=1.0  code_quality=0.8333
             maintainability=0.8315  idiomatic=0.55  token_efficiency=0.0447
```

`test_coverage=1.0` ⇒ `cargo test` built the crate and all 4 tests passed; no skipped/ignored tests (`grep '#[ignore]'` = 0).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 220 (lib 143, main 9, tests 68) |
| Files | 14 (incl. Cargo.lock, README) |
| Dependencies | 7 (5 runtime + 2 dev) |
| Tests total | 4 |
| Tests effective | 4 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

Full list in `findings.jsonl`:

1. [low] Mutex lock uses `unwrap()`, panics on poisoned lock — `src/lib.rs:93,104,117,123,137`
2. [info] Validation errors return 422 rather than 400 — `src/lib.rs:73,76` (requirement still satisfied)

## Reproduce

```bash
cd experiments/adrianco/experiment-123-claude56-fractional/rest-api-crud/runs/effort=medium_language=rust_model=claude-sonnet-5-5_prompt=neutral/rep1
cat scores.json                                  # stored mechanical scores
grep -rnE '#\[ignore\]' . --include='*.rs'       # skip detection → 0
grep -rnE '#\[tokio::test\]' tests/api.rs        # 4 tests
# build/test deliberately NOT re-run (test_coverage=1.0 already recorded)
```
