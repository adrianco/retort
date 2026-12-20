# Evaluation: rest-api-crud · agent=codex effort=low language=rust model=gpt-6.3-astra prompt=neutral · rep 1

## Summary

- **Factors:** language=rust, model=gpt-6.3-astra, agent=codex, effort=low, prompt=neutral
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing
- **Tests:** 4 passed / 0 failed / 0 skipped (4 effective)
- **Build:** pass — from `test_coverage=1.0` (scores.json)
- **Lint:** pass — `code_quality=0.789` (scores.json); no skip/ignore markers
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 3 info)

Build and test results are read from the run's `scores.json` (inline-gate scores), not re-run, per the skill: `test_coverage=1.0` ⇒ `cargo build` + all tests passed; `defect_rate=1.0` confirms. `code_quality=0.789`, `idiomatic=0.82`, `maintainability=0.576`.

The `prompt=neutral` factor file (`prompts/neutral.md`) prescribes no methodology and adds no checkable instructions, so there are no `P*` requirements; the pinned `REQUIREMENTS.json` (R1–R12) is the complete checklist.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `main.rs:109 create` — INSERT ... RETURNING id; test `lifecycle` |
| R2 | GET /books lists all | ✓ implemented | `main.rs:127 list`; test `filter_by_author` lists `[a,b]` |
| R3 | GET /books ?author= filter | ✓ implemented | `main.rs:122 Filter`, `:133` WHERE author=?1; test asserts filtered result |
| R4 | GET /books/{id} single (404) | ✓ implemented | `main.rs:139 fetch` with `.optional()?.ok_or_else(missing)`; test checks 200 then 404 |
| R5 | PUT /books/{id} updates | ✓ implemented | `main.rs:155 update`, row-count 0 ⇒ 404; test `lifecycle` updates |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `main.rs:175 delete`, row-count 0 ⇒ 404; test deletes then expects 404 |
| R7 | SQLite / embedded DB | ✓ implemented | `Cargo.toml` rusqlite bundled; `main.rs:188` CREATE TABLE; file `books.sqlite3` |
| R8 | JSON + appropriate status codes | ✓ implemented | 201/200/404/400/415/405 returned; all bodies JSON (`IntoResponse` for `Error`, `main.rs:22`) |
| R9 | Validation: title & author required | ✓ implemented | `main.rs:67 validate` trims + rejects empty; test `required_fields` (see low finding re: 422 vs 400) |
| R10 | GET /health | ✓ implemented | `main.rs:194` route returns `{"status":"ok"}`; test `health` |
| R11 | README with setup/run | ✓ implemented | `README.md` — build/test/run commands + curl examples + status-code docs |
| R12 | ≥ 3 tests | ✓ implemented | `tests.rs` has 4 `#[tokio::test]` fns; `test_coverage=1.0` |

## Build & Test

Not re-run (per skill §2 — stored scores are authoritative). From `scores.json`:

```text
test_coverage = 1.0   # cargo build + cargo test: all passed
defect_rate   = 1.0   # build+test succeeded
code_quality  = 0.789
idiomatic     = 0.82
maintainability = 0.576
```

Tests (`tests.rs`, via `tower::ServiceExt::oneshot` against an in-memory SQLite router):
`health`, `lifecycle` (full CRUD + 404s), `filter_by_author`, `required_fields` (422 on missing/blank title/author for POST and PUT). Zero `#[ignore]`/skip markers.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 335 (main.rs 214, tests.rs 121) |
| Files (excl. target/) | 13 |
| Dependencies (Cargo.toml) | 4 runtime + 1 dev (axum, rusqlite, serde, serde_json, tokio; tower dev) |
| Tests total | 4 |
| Tests effective | 4 |
| Skip ratio | 0% |
| Build duration | not re-run (scores from scores.json) |

## Findings

Top findings (full list in `findings.jsonl`):

1. [low] R9 — validation rejects with 422 (Unprocessable Entity), while REQUIREMENTS.json R9's `how_to_verify` references 400. Defensible and documented in README; noted for cross-run comparison.
2. [info] Enhancement — 404 route fallback, 405 method-not-allowed fallback, and JsonRejection mapping (400 malformed JSON / 415 wrong content-type) beyond the spec.
3. [info] Enhancement — blocking rusqlite access kept off the async runtime via `spawn_blocking`.
4. [info] Observation — a single `Mutex<Connection>` serializes DB access; fine for the task, not a spec defect.

## Reproduce

```bash
cd "experiments/adrianco/experiment-115-gpt63-astra/rest-api-crud/runs/agent=codex_effort=low_language=rust_model=gpt-6.3-astra_prompt=neutral/rep1"
cat scores.json                       # stored build/test/lint scores (authoritative; not re-run)
grep -rnE "#\[ignore\]" . --include="*.rs" | wc -l   # 0 skips
# To re-verify from scratch (optional, slow): cargo test --locked
```
