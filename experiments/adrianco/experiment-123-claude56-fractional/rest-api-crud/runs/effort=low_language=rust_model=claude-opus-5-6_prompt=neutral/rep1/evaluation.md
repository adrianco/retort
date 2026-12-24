# Evaluation: rest-api-crud · effort=low language=rust model=claude-opus-5-6 prompt=neutral · rep 1

## Summary

- **Factors:** language=rust, model=claude-opus-5-6, prompt=neutral, effort=low
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing
- **Tests:** 11 passed / 0 failed / 0 skipped (11 effective) — from `test_coverage=1.0` in `scores.json`
- **Build:** pass (not re-run; `test_coverage=1.0` ⇒ build + tests succeeded)
- **Lint:** pass — `code_quality=0.8333` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 1 low, 2 info)

Scores read from `scores.json` (inline gate output): `test_coverage=1.0`,
`defect_rate=1.0`, `code_quality=0.8333`, `maintainability=0.9156`,
`idiomatic=0.85`, `token_efficiency=0.1212`. Build/test/lint were **not re-run**.

## Requirements

Checklist pinned from `rest-api-crud/REQUIREMENTS.json` (constant 12-item denominator).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `handlers.rs:51 create`, `db.rs:45 create` INSERT…RETURNING; `tests/api.rs:50 create_then_get` |
| R2 | GET /books lists all | ✓ implemented | `handlers.rs:58 list`, `db.rs:58 list(None)`; `tests/api.rs:104` |
| R3 | GET /books ?author= filter | ✓ implemented | `handlers.rs:62`, `db.rs:63 WHERE author=?1 COLLATE NOCASE`; `tests/api.rs:117` |
| R4 | GET /books/{id} single (404) | ✓ implemented | `handlers.rs:70 get`, `db.rs:74 get`; `tests/api.rs:161` 404 case |
| R5 | PUT /books/{id} updates | ✓ implemented | `handlers.rs:78 update`, `db.rs:86 update` UPDATE…RETURNING; `tests/api.rs:128` |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `handlers.rs:87 delete`, `db.rs:99 delete`; `tests/api.rs:145` (204 then 404) |
| R7 | Data stored in SQLite | ✓ implemented | `db.rs` rusqlite (bundled) `Cargo.toml:9`; `tests/api.rs:176 data_survives_reopening_the_database` |
| R8 | JSON responses + correct codes | ✓ implemented | 201/200/204/404/400/405/415 across `handlers.rs`/`error.rs`; `tests/api.rs:157 errors_are_json_with_matching_status` |
| R9 | Validation: title & author required | ✓ implemented | `model.rs:32 validate` (non-blank); `tests/api.rs:77 invalid_bodies_are_rejected` + `model.rs:76` unit test |
| R10 | GET /health | ✓ implemented | `handlers.rs:46 health`, `lib.rs:14`; `tests/api.rs:43 health_is_ok` |
| R11 | README with setup/run | ✓ implemented | `README.md` setup, env vars, endpoints, curl examples |
| R12 | ≥3 unit/integration tests | ✓ implemented | 9 integration tests in `tests/api.rs` + 2 unit tests in `model.rs`; `test_coverage=1.0` |

## Build & Test

Not re-run per skill policy — stored scores stand in:

```text
scores.json: test_coverage=1.0  (build + all tests passed)
             defect_rate=1.0    (build+test succeeded)
             code_quality=0.8333 (lint/quality)
```

Skip scan (`#[ignore]` / `#[cfg(ignore)]`): 0 — no disabled tests.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 600 (src/*.rs + tests/*.rs, `wc -l`) |
| Files (src + tests) | 7 |
| Dependencies (Cargo.toml) | 5 runtime + 2 dev |
| Tests total | 11 |
| Tests effective | 11 |
| Skip ratio | 0% |
| Build duration | not re-run |

## Findings

Top findings (full list in `findings.jsonl`) — no critical/high/medium items:

1. [low] All DB access serialized through a single `Arc<Mutex<Connection>>` (`db.rs:10`,`db.rs:38`) — no pool; fine for the task.
2. [info] `?author=` is an exact case-insensitive match, not substring (`db.rs:63`, documented `README.md:39`) — conforms to spec.
3. [info] Health check runs an indirect count query (`db.rs:42`) — works; a plain `SELECT 1` would be lighter.

Notable strengths (not deductions): parameterized SQL with a tested injection
attempt (`tests/api.rs:123`), correct 400/404/405/415 status mapping via typed
rejection → `ApiError` conversions (`error.rs`), full-replacement PUT via
`RETURNING`, graceful shutdown (`main.rs:13`), and a persistence-across-reopen test.

## Reproduce

```bash
cd experiments/adrianco/experiment-123-claude56-fractional/rest-api-crud/runs/effort=low_language=rust_model=claude-opus-5-6_prompt=neutral/rep1
cat scores.json                                   # stored mechanical scores (not re-run)
grep -rnE "#\[ignore\]" . --include="*.rs" | wc -l # skip scan -> 0
grep -rnE "#\[(tokio::)?test\]" src tests          # 11 tests
wc -l src/*.rs tests/*.rs                           # LOC
# optional full verify: cargo test   (slow; scores already captured it)
```
