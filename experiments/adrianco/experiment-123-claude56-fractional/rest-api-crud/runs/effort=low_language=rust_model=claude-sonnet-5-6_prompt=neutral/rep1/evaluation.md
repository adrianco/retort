# Evaluation: effort=low_language=rust_model=claude-sonnet-5-6_prompt=neutral · rep 1

## Summary

- **Factors:** language=rust, model=claude-sonnet-5-6, prompt=neutral, effort=low
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 5 passed / 0 failed / 0 skipped (5 effective) — from `test_coverage=1.0`
- **Build:** pass — not re-run (`test_coverage=1.0` in scores.json ⇒ build + all tests passed)
- **Lint:** pass — `code_quality=0.833` (scores.json)
- **Architecture:** see `summary/index.md`
- **Findings:** 2 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 2 info)

## Requirements

Checklist is the pinned `rest-api-crud/REQUIREMENTS.json` (constant denominator across runs).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `src/lib.rs:68` create_book → `src/db.rs:29` insert (RETURNING *) |
| R2 | GET /books lists all books | ✓ implemented | `src/lib.rs:84` list_books → `src/db.rs:39` list |
| R3 | GET /books supports ?author= filter | ✓ implemented | `src/lib.rs:79` ListParams.author; `src/db.rs:41` `author = ?1 COLLATE NOCASE`; test `tests/api.rs:93` |
| R4 | GET /books/{id} returns one book (404 if absent) | ✓ implemented | `src/lib.rs:93` get_book, `.ok_or(BOOK_NOT_FOUND)`; test `tests/api.rs:72` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `src/lib.rs:100` update_book → `src/db.rs:52` update (RETURNING *) |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `src/lib.rs:111` delete_book → `src/db.rs:62` delete; 204/404 |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `src/db.rs:7` CREATE TABLE; rusqlite bundled in `Cargo.toml` |
| R8 | JSON responses with appropriate HTTP status codes | ✓ implemented | 201/200/204/404 in handlers; `src/error.rs:22` 400/405/415/422/500 |
| R9 | Input validation: title and author required | ✓ implemented | `src/models.rs:34` validate() + non_blank; test `tests/api.rs:101` |
| R10 | GET /health health-check | ✓ implemented | `src/lib.rs:63` health (SELECT 1); test `tests/api.rs:38` |
| R11 | README.md with setup and run instructions | ✓ implemented | `README.md` setup/run/test/endpoints documented |
| R12 | At least 3 unit/integration tests | ✓ implemented | `tests/api.rs` — 5 `#[tokio::test]` fns; `test_coverage=1.0` |

## Build & Test

Not re-run per skill policy — stored scores stand in for the toolchain.

```text
scores.json: test_coverage=1.0, defect_rate=1.0  ⇒ cargo build + cargo test passed
code_quality=0.833  maintainability=0.911  idiomatic=0.9
```

```text
tests/api.rs: 5 #[tokio::test] functions (health_check, crud_lifecycle,
list_and_filter_by_author, rejects_invalid_input, routing_errors_are_json)
0 #[ignore] / skipped
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only, src + tests) | 470 |
| Files (excl. target/) | 17 |
| Dependencies (Cargo.toml runtime) | 5 (axum, rusqlite, serde, serde_json, tokio) + 1 dev (tower) |
| Tests total | 5 |
| Tests effective | 5 |
| Skip ratio | 0% |
| Build duration | not re-run |

## Findings

No defects. Top items (full list in `findings.jsonl`):

1. [info] Error handling and responses exceed the spec (405/415/422 + Location header)
2. [info] Blocking SQLite work offloaded from async threads via `spawn_blocking`

## Reproduce

```bash
cd "/Users/adriancockcroft/code/retort/experiments/adrianco/experiment-123-claude56-fractional/rest-api-crud/runs/effort=low_language=rust_model=claude-sonnet-5-6_prompt=neutral/rep1"
cat scores.json                                        # stored build/test/quality scores
cat ../../../REQUIREMENTS.json                          # pinned checklist
grep -rE "#\[ignore\]" . --include="*.rs" | wc -l       # 0 skips
grep -rE "#\[tokio::test\]|#\[test\]" . --include="*.rs" | wc -l  # 5 tests
# optional full re-run (not required): cargo test
```
