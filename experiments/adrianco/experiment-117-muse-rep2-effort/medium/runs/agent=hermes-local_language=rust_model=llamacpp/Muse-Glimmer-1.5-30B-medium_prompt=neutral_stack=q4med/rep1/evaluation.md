# Evaluation: rust · hermes-local · Muse-Glimmer-1.5-30B-medium · q4med · rep 1

## Summary

- **Factors:** language=rust, agent=hermes-local, model=llamacpp/Muse-Glimmer-1.5-30B-medium, prompt=neutral, stack=q4med
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing
- **Tests:** 4 passed / 0 failed / 0 skipped (4 effective)
- **Build:** pass — from `test_coverage=1.0` in `scores.json` (build+test gate)
- **Lint:** pass — `code_quality=0.8333` in `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info)

All stored scores (`scores.json`): test_coverage=1.0, defect_rate=1.0, code_quality=0.833, maintainability=0.748, idiomatic=0.72, token_efficiency=0.0137. Build/tests were **not** re-run — scores read from the archive per the skill.

## Requirements

Checklist is the pinned `../../../REQUIREMENTS.json` (rest-api-crud, 12 fixed items).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `src/lib.rs:113 create_book`, INSERT at `:122`; test `tests/api.rs:54` |
| R2 | GET /books lists all | ✓ implemented | `src/lib.rs:157 list_books` / `query_books:150`; test `tests/api.rs:190` |
| R3 | GET /books ?author= filter | ✓ implemented | `src/lib.rs:145` WHERE author COLLATE NOCASE; test `tests/api.rs:198` |
| R4 | GET /books/{id} (404 if absent) | ✓ implemented | `src/lib.rs:169 get_book`, 404 at `:181`; tests `tests/api.rs:67,80` |
| R5 | PUT /books/{id} updates | ✓ implemented | `src/lib.rs:186 update_book`, UPDATE at `:196`; test `tests/api.rs:88` |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `src/lib.rs:220 delete_book`; test `tests/api.rs:110` |
| R7 | Data stored in SQLite | ✓ implemented | `src/lib.rs:54` Connection::open + `init_db:41`; persistence test `tests/api.rs:227` reopens the file |
| R8 | JSON responses + HTTP codes | ✓ implemented | 201/200/204/400/404/500 across handlers; `api_error:74` JSON errors |
| R9 | Validation: title+author required | ✓ implemented | `src/lib.rs:78 validate` → 400; test `tests/api.rs:144` |
| R10 | GET /health | ✓ implemented | `src/lib.rs:70 health` → `{"status":"ok"}`; test `tests/api.rs:46` |
| R11 | README with setup/run | ✓ implemented | `README.md` Setup/Run/Build-Test/API/Examples sections |
| R12 | ≥ 3 tests | ✓ implemented | 4 `#[tokio::test]` in `tests/api.rs`; test_coverage=1.0 |

## Build & Test

Not re-run — stored scores used (skill Step 2). Evidence from `scores.json`:

```text
test_coverage = 1.0   → build succeeded and all tests passed (build+test gate)
defect_rate   = 1.0   → build+test succeeded
code_quality  = 0.8333
```

Agent's own log (`_agent_stdout.log`) corroborates: "`cargo test` — 4 passed" plus a live `cargo run` + curl smoke test.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source: lib.rs+main.rs) | 260 |
| Lines of code (tests) | 257 |
| Files (source, excl. build/meta) | 9 |
| Dependencies (Cargo.toml) | 5 runtime + 2 dev |
| Tests total | 4 |
| Tests effective | 4 |
| Skip ratio | 0% |
| Tokens (total / api calls) | 672,274 / 25 |

## Findings

No requirement, build, test, or skipped-test findings. Three info-level enhancements (full list in `findings.jsonl`):

1. [info] Validation exceeds spec — trims blanks, range-checks `year` 0..=2100, rejects empty isbn (`src/lib.rs:78-100`)
2. [info] `?author=` filter is case-insensitive exact match (`src/lib.rs:145`)
3. [info] All DB access serialized through a single `Mutex<Connection>` (`src/lib.rs:38`) — fine at task scale

## Reproduce

```bash
cd "experiments/adrianco/experiment-117-muse-rep2-effort/medium/runs/agent=hermes-local_language=rust_model=llamacpp/Muse-Glimmer-1.5-30B-medium_prompt=neutral_stack=q4med/rep1"
cat scores.json                                          # stored build/test/lint scores (not re-run)
cat ../../../REQUIREMENTS.json                           # pinned 12-item checklist
grep -rnE "#\[(tokio::)?test\]" tests/ --include="*.rs"  # 4 tests
grep -rnE "#\[ignore\]" . --include="*.rs"               # 0 skips
# Optional fresh verification (compiled language — slow):
# cargo test
```
