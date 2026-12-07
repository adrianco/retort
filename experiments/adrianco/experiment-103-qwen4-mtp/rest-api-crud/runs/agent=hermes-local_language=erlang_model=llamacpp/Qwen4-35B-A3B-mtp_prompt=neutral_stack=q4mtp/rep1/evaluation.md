# Evaluation: agent=hermes-local language=erlang model=llamacpp/Qwen4-35B-A3B-mtp prompt=neutral stack=q4mtp · rep 1

## Summary

- **Factors:** language=erlang, model=llamacpp/Qwen4-35B-A3B-mtp, agent=hermes-local, prompt=neutral, stack=q4mtp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing
- **Tests:** 16 passed / 0 failed / 0 skipped (16 effective)
- **Build:** pass — from `test_coverage=1.0` (scores.json); builds under `warnings_as_errors`
- **Lint:** pass — `code_quality=1.0` (scores.json); 0 warnings
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info)

Mechanical scores are read from `scores.json` (inline gate output); not re-run.
`test_coverage=1.0` ⇒ build + all tests passed. `code_quality=1.0` ⇒ lint clean.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `books_handler.erl:59-76` POST → `books_store:create_book`; `books_store.erl:182-194`; test `create_and_fetch_book` |
| R2 | GET /books lists all books | ✓ implemented | `books_handler.erl:56-58`; `books_store.erl:205-210`; test `lists_all_books` |
| R3 | GET /books ?author= filter | ✓ implemented | `books_handler.erl:107-113` author_filter; `books_store.erl:214-219`; tests `filters_by_author` (HTTP + store) |
| R4 | GET /books/{id} single book (404 if absent) | ✓ implemented | `books_handler.erl:81-85`; `books_store.erl:196-203`; test `get_missing_book_returns_404` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `books_handler.erl:86-95`; `books_store.erl:221-243`; test `update_book` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `books_handler.erl:96-100`; `books_store.erl:247-261`; test `delete_book` (204 then 404) |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | Mnesia `disc_copies` table, on-disk schema — `books_store.erl:38-67`; README documents it as the SQLite-equivalent embedded DB |
| R8 | JSON responses + appropriate HTTP codes | ✓ implemented | 201/200/204/400/404/405/500 mapped in `books_handler.erl:51-158`; `send_json`/`send_error` set content-type JSON |
| R9 | Input validation: title & author required | ✓ implemented | `books_store.erl:120-147` validate/required_text; tests `create_rejects_invalid_input`, `validates_required_fields` (incl. whitespace-only, null, non-string) |
| R10 | GET /health endpoint | ✓ implemented | `books_handler.erl:51-54` returns `{"status":"ok"}`; test `health_endpoint` |
| R11 | README with setup & run instructions | ✓ implemented | `README.md` — build (`rebar3 compile`), run (`rebar3 shell`), curl examples, endpoint table |
| R12 | ≥ 3 unit/integration tests | ✓ implemented | 16 tests across `books_store_tests.erl` (7) and `books_api_http_tests.erl` (9); `test_coverage=1.0` |

## Build & Test

Not re-run — mechanical scores read from `scores.json`:

```text
{"code_quality": 1.0, "test_coverage": 1.0, "defect_rate": 1.0,
 "maintainability": 0.812, "token_efficiency": 0.0, "idiomatic": 0.0}
```

- `test_coverage=1.0` ⇒ `rebar3 eunit` built the project and all tests passed.
- `code_quality=1.0` ⇒ clean compile (rebar.config sets `warnings_as_errors`).
- `token_efficiency`/`idiomatic` 0.0 are unscored channels for this stack, not failures.

Test inventory (grep, 0 skips): `books_store_tests` 7 + `books_api_http_tests` 9 = 16 effective.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 480 (src: books_handler 157, books_store 281, sup 23, app 19) |
| Lines of code (tests) | 327 |
| Files (src + test) | 7 (+ rebar.config, rebar.lock, README) |
| Dependencies | 1 direct (cowboy 2.21.0); 5 resolved in rebar.lock |
| Tests total | 16 |
| Tests effective | 16 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

All findings are informational (0 critical/high/medium/low). Full list in `findings.jsonl`:

1. [info] `?author=` filter is a case-insensitive substring match, not exact — acceptable per spec.
2. [info] PUT performs a full-resource replace and re-validates title/author — correct PUT semantics.
3. [info] Uses older `string:str/2` / `string:to_lower/1` API — compiles clean under `warnings_as_errors`.

No requirement is missing or partial; no skipped/disabled tests; no build/test/lint failures.

## Reproduce

```bash
cd "experiments/adrianco/experiment-103-qwen4-mtp/rest-api-crud/runs/agent=hermes-local_language=erlang_model=llamacpp/Qwen4-35B-A3B-mtp_prompt=neutral_stack=q4mtp/rep1"
cat scores.json                                  # mechanical scores (not re-run)
cat ../../../../REQUIREMENTS.json                # pinned R1..R12 checklist
grep -rniE "skip" test/                          # 0 skips
find src test -name '*.erl' | xargs wc -l        # LOC
# optional, slow: rebar3 eunit                   # rebuilds + runs all 16 tests
```
