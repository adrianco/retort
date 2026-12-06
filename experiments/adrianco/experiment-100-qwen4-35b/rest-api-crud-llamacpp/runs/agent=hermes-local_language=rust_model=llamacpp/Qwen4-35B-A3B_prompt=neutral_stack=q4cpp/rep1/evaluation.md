# Evaluation: rest-api-crud · q4cpp / neutral · rep 1

## Summary

- **Factors:** language=rust, model=llamacpp/Qwen4-35B-A3B, agent=hermes-local, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing
- **Tests:** 7 passed / 0 failed / 0 skipped (7 effective) — from `test_coverage=1.0` in `scores.json` (build + all tests passed)
- **Build:** pass (not re-run — `test_coverage=1.0` ⇒ `cargo build` + `cargo test` succeeded; agent stdout: "cargo build: clean, zero warnings")
- **Lint:** pass — `code_quality=0.8333` from `scores.json`; 0 compiler warnings reported
- **Architecture:** see `summary/index.md`
- **Findings:** 2 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 2 info)

Clean, idiomatic implementation. Every pinned requirement is satisfied with
code and test evidence; no skipped/ignored tests; no defects found.

## Requirements

Checklist is the pinned `REQUIREMENTS.json` (constant 12-item denominator for this task).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `src/handlers.rs:41 create_book` → `db.rs:34 create`; test `tests/api.rs:66 create_then_get_book` (201) |
| R2 | GET /books lists all | ✓ implemented | `src/handlers.rs:51 list_books` → `db.rs:52 list(None)`; test `api.rs:145` (3 books) |
| R3 | GET /books ?author= filter | ✓ implemented | `handlers.rs:18 ListQuery.author` → `db.rs:55-64` LIKE; test `api.rs:150` |
| R4 | GET /books/{id}, 404 if absent | ✓ implemented | `handlers.rs:60 get_book` → `db.rs:79 get`; 404 at `handlers.rs:66`; test `api.rs:227` |
| R5 | PUT /books/{id} updates | ✓ implemented | `handlers.rs:71 update_book` → `db.rs:93 update`; test `api.rs:162` (+404 at :191) |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `handlers.rs:84 delete_book` → `db.rs:112 delete`; test `api.rs:202` (204 + re-delete 404) |
| R7 | SQLite / embedded persistence | ✓ implemented | `db.rs:17-27` `Connection::open` + `CREATE TABLE books`; rusqlite bundled in `Cargo.toml` |
| R8 | JSON responses + correct codes | ✓ implemented | `error.rs:18 IntoResponse`; 201/200/204/400/404 across handlers; asserted throughout `api.rs` |
| R9 | Validation: title & author required | ✓ implemented | `validation.rs:10-21` (trim + non-empty → 400); test `api.rs:90 create_requires_title_and_author` |
| R10 | GET /health | ✓ implemented | `handlers.rs:36 health` returns `{"status":"ok"}`; test `api.rs:58` |
| R11 | README with setup/run | ✓ implemented | `README.md` — features, requirements, setup & run, curl examples, status-code table |
| R12 | ≥ 3 unit/integration tests | ✓ implemented | 7 `#[tokio::test]` in `tests/api.rs`; `test_coverage=1.0` (all ran & passed) |

No prompt-factor requirements: `prompt=neutral` is the neutral baseline (no extra `P*` instructions).

## Build & Test

Not re-run per the evaluate-run skill — mechanical scores already computed and stored.

```text
scores.json: test_coverage=1.0  defect_rate=1.0  code_quality=0.8333
             maintainability=0.9295  idiomatic=0.9  token_efficiency=0.0059
# test_coverage=1.0 ⇒ `cargo build` + `cargo test` succeeded, all tests passed.
```

```text
tests/api.rs — 7 #[tokio::test], 0 #[ignore]:
  health_returns_ok, create_then_get_book, create_requires_title_and_author,
  list_and_filter_by_author, update_book, delete_book, get_missing_book_returns_404
→ 7 passed / 0 failed / 0 skipped
agent stdout: "cargo build: clean, zero warnings" / "cargo test: 7/7 passed" + live-server smoke test
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only, src/ + tests/) | 600 (368 src, 232 tests) |
| Files (source, excl. build artifacts) | 10 (8 .rs + Cargo.toml + README.md) |
| Dependencies (Cargo.toml) | 5 runtime + 2 dev |
| Tests total | 7 |
| Tests effective (passed+failed) | 7 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

Full list in `findings.jsonl`. No defects — only beyond-spec enhancements:

1. [info] `?author=` filter is case-insensitive substring match (exceeds R3)
2. [info] Validation rejects whitespace-only title/author, not just absent fields (exceeds R9)

## Reproduce

```bash
cd "experiments/adrianco/experiment-100-qwen4-35b/rest-api-crud-llamacpp/runs/agent=hermes-local_language=rust_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                                   # stored mechanical scores (no re-run)
cat ../../../REQUIREMENTS.json                    # pinned 12-item checklist
grep -rE "#\[ignore\]" . --include="*.rs"         # 0 skips
grep -cE "#\[tokio::test\]" tests/api.rs          # 7 tests
# optional full re-run: cargo test --quiet
```
