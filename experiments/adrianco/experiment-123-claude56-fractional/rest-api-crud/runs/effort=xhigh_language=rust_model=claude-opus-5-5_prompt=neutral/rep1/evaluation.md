# Evaluation: effort=xhigh_language=rust_model=claude-opus-5-5_prompt=neutral · rep 1

## Summary

- **Factors:** language=rust, model=claude-opus-5-5, prompt=neutral, effort=xhigh
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 31 passed / 0 failed / 0 skipped (31 effective) — from `test_coverage=1.0`
- **Build:** pass — from `scores.json` (`defect_rate=1.0`, `test_coverage=1.0`); not re-run
- **Lint:** pass — `code_quality=0.833`, `idiomatic=0.88` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 5 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 5 info)

## Requirements

Checklist from the pinned `rest-api-crud/REQUIREMENTS.json` (fixed denominator = 12).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `handlers.rs:77 create_book` → `db.rs:78 create` (INSERT ... RETURNING); test `api.rs:104` |
| R2 | GET /books lists all | ✓ implemented | `handlers.rs:63 list_books` → `db.rs:93 list`; test `api.rs:240` |
| R3 | GET /books ?author= filter | ✓ implemented | `handlers.rs:68`, `db.rs:93` LIKE+ESCAPE; test `api.rs:267-283` |
| R4 | GET /books/{id}, 404 if absent | ✓ implemented | `handlers.rs:92 get_book`, `book_not_found`; test `api.rs:223` |
| R5 | PUT /books/{id} updates | ✓ implemented | `handlers.rs:104 update_book` → `db.rs:123 update`; tests `api.rs:286,320` |
| R6 | DELETE /books/{id} | ✓ implemented | `handlers.rs:118 delete_book` → `db.rs:152 delete` (204); test `api.rs:392` |
| R7 | Data stored in SQLite | ✓ implemented | `db.rs` rusqlite bundled; persistence test `api.rs:428` across restarts |
| R8 | JSON responses + correct codes | ✓ implemented | `error.rs` 400/404/405/500, `handlers.rs` 201/200/204; Content-Type asserted `api.rs:121` |
| R9 | title & author required | ✓ implemented | `validation.rs:31-40 required`; tests `api.rs:140`, `validation.rs:268` |
| R10 | GET /health | ✓ implemented | `handlers.rs:38 health`, `lib.rs:28`; test `api.rs:96` |
| R11 | README with setup/run | ✓ implemented | `README.md` (6977 bytes) setup + run instructions |
| R12 | ≥3 unit/integration tests | ✓ implemented | 31 tests (15 e2e + 16 unit), `test_coverage=1.0` |

No prompt-factor file applies (`prompt=neutral` is retort's baseline instruction, not a `prompts/<level>.md` checklist), so there are no `P*` requirements.

## Build & Test

Build/test/lint were **not re-run** — scores were read from the archive's `scores.json`
(this run was scored inline as a gate, so no `retort.db` row exists yet):

```text
scores.json
{"code_quality": 0.833, "token_efficiency": 0.0244, "test_coverage": 1.0,
 "defect_rate": 1.0, "maintainability": 0.704, "idiomatic": 0.88}
```

- `test_coverage=1.0` ⇒ `cargo test` built and all tests passed.
- `defect_rate=1.0` ⇒ build + test succeeded.
- 31 test functions discovered statically (src/db.rs:6, src/validation.rs:10, tests/api.rs:15); 0 `#[ignore]`.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source + tests) | 1564 |
| Source files | 8 (.rs) |
| Dependencies | 9 (+3 dev) |
| Tests total | 31 |
| Tests effective | 31 |
| Skip ratio | 0% |
| Build duration | not re-run (gated inline) |

## Findings

All 5 findings are `info` enhancements beyond spec — no defects:

1. [info] Validation collects all field errors at once (`validation.rs:27`)
2. [info] PATCH alias + absent-vs-null partial updates (`db.rs:123`, `lib.rs:37`)
3. [info] LIKE wildcards escaped in author filter (`db.rs:174`)
4. [info] WAL / busy timeout / graceful shutdown / poison recovery / spawn_blocking
5. [info] ISBN format + year range validation (`validation.rs:87,188`)

## Reproduce

```bash
cd "experiments/adrianco/experiment-123-claude56-fractional/rest-api-crud/runs/effort=xhigh_language=rust_model=claude-opus-5-5_prompt=neutral/rep1"
cat scores.json                                   # stored mechanical scores (not re-run)
grep -rnE "#\[ignore\]" . --include="*.rs"        # 0 skips
grep -rcE "#\[(tokio::)?test\]" src tests          # test counts per file
# optional full re-run (slow; scores already stored):
# cargo test
```
