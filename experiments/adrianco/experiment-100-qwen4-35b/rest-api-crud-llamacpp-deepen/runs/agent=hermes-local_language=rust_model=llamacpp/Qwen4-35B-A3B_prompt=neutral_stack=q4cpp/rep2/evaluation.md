# Evaluation: agent=hermes-local_language=rust_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp · rep 2

## Summary

- **Factors:** language=rust, model=llamacpp/Qwen4-35B-A3B, agent=hermes-local, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`). Prompt `neutral` adds no checkable instruction beyond "include tests", which is covered by R12.
- **Tests:** 17 passed / 0 failed / 0 skipped (17 effective) — 5 unit (`models.rs`), 3 unit (`store.rs`), 9 integration (`tests/api.rs`). `test_coverage=1.0` from `scores.json`.
- **Build:** pass (derived from `test_coverage=1.0`/`defect_rate=1.0`; not re-run per skill)
- **Lint:** `code_quality=0.833` (maintainability 0.848, idiomatic 0.85) — not re-run
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 3 info)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates (title, author, year, isbn) | ✓ implemented | `src/handlers.rs:71 create_book` → `src/store.rs:68 create`; test `create_book_returns_201_with_generated_id` |
| R2 | GET /books lists all | ✓ implemented | `src/handlers.rs:82 list_books`, `src/store.rs:105`; test `list_books_supports_author_filter` |
| R3 | ?author= filter | ✓ implemented | `src/handlers.rs:60 ListParams`, `src/store.rs:91-104` LIKE filter; tested at `tests/api.rs:150` |
| R4 | GET /books/{id}, 404 if absent | ✓ implemented | `src/handlers.rs:92 get_book`, `src/store.rs:130` not_found; test `get_book_by_id` |
| R5 | PUT /books/{id} updates | ✓ implemented | `src/handlers.rs:102 update_book`, `src/store.rs:135 update`; test `update_book_replaces_fields` |
| R6 | DELETE /books/{id} | ✓ implemented | `src/handlers.rs:115 delete_book` (204/404); test `delete_book_returns_204_and_is_idempotent_guarded` |
| R7 | SQLite persistence | ✓ implemented | `Cargo.toml` rusqlite 0.43 bundled; `src/store.rs:13 SCHEMA`, file `books.db` by default (`src/main.rs:5`) |
| R8 | JSON responses + correct status codes | ✓ implemented | `src/error.rs:41-49` JSON errors; 201/200/204/400/404 asserted across `tests/api.rs` |
| R9 | title & author required | ✓ implemented | `src/models.rs:41 validate` (blank rejected); tests `create_book_without_title_or_author_is_400` + 4 unit tests |
| R10 | GET /health | ✓ implemented | `src/handlers.rs:66 health`; test `health_check_returns_ok` |
| R11 | README with setup/run | ✓ implemented | `README.md` "Setup & run", env-var table, endpoint table |
| R12 | ≥ 3 tests | ✓ implemented | 17 tests, `test_coverage=1.0` |

Enhancements beyond spec: JSON 400 for malformed bodies and non-numeric ids (`src/handlers.rs:42-57`), LIKE-wildcard escaping in the author filter, poisoned-mutex recovery (`src/store.rs:32-36`), 1 MiB body cap.

## Build & Test

```text
(not re-run — evaluate-run step 2)
scores.json: test_coverage=1.0 defect_rate=1.0 code_quality=0.8333 maintainability=0.8480 idiomatic=0.85 token_efficiency=0.0091
```

```text
Agent-reported (_agent_stdout.log): cargo test 17/17 pass (8 unit + 9 integration), zero compiler warnings
grep '#[ignore]' src tests → 0
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only, `src/`) | 533 |
| Lines of test code (`tests/`) | 244 |
| Files (excl. target/.git) | 25 (includes harness artifacts) |
| Dependencies | 5 runtime + 1 dev (axum, tokio, serde, serde_json, rusqlite; tower) |
| Tests total | 17 |
| Tests effective | 17 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

All findings (full list in `findings.jsonl`):

1. [low] Synchronous rusqlite calls under a std `Mutex` inside async handlers (`src/store.rs:11`, `src/handlers.rs:77`)
2. [info] Every error response is JSON, including malformed bodies and bad ids (enhancement)
3. [info] Author filter is LIKE-escaped case-insensitive substring (enhancement)
4. [info] year/isbn accepted without range/format checks (not required by spec)

## Reproduce

```bash
cd "<run_dir>"
cat scores.json
cat ../../../../REQUIREMENTS.json
grep -rnE '#\[ignore\]' src tests | wc -l
wc -l src/*.rs tests/*.rs
# full test run if needed: cp -r . /tmp/eval && cd /tmp/eval && cargo test
```
