# Evaluation: agent=hermes-local language=erlang model=llamacpp/Qwen4-35B-A3B prompt=neutral stack=q4cpp · rep 1

## Summary

- **Factors:** language=erlang, agent=hermes-local, model=llamacpp/Qwen4-35B-A3B, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned checklist `REQUIREMENTS.json`)
- **Tests:** 50 passed / 0 failed / 0 skipped (50 effective) — 31 EUnit + 19 Common Test
- **Build:** pass — `test_coverage=1.0` from `scores.json` (build + all tests passed)
- **Lint:** pass — `code_quality=1.0` from `scores.json`
- **Architecture:** `run-summary` skill unavailable in this environment; architecture summarized inline below.
- **Findings:** 2 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 1 info)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `src/books_handler.erl` `from_json/2` collection → `books_validate:validate` + `books_store:create` → 201 + `Location`; CT `create_book` |
| R2 | GET /books lists all books | ✓ implemented | `src/books_handler.erl` `to_json/2` collection → `books_store:all/0`; CT `list_books` |
| R3 | GET /books ?author= filter | ✓ implemented | `author_filter/1` + `books_store:filter_by_author/1` (case-insensitive substring); CT `filter_by_author` |
| R4 | GET /books/{id} single book (404 if absent) | ✓ implemented | `to_json/2` item → `books_store:get/1` → 200/404; CT `get_book_by_id`, `get_unknown_book` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `from_json/2` item → `books_store:update/2` → 200/404; CT `update_book`, `update_unknown_book` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `delete_resource/2` → `books_store:delete/1` → 204/404; CT `delete_book`, `delete_unknown_book` |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `src/books_store.erl` — Mnesia `disc_copies` (OTP embedded DB), transactional writes, persisted under `books_data/` |
| R8 | JSON responses + appropriate status codes | ✓ implemented | `jsx:encode` throughout; 200/201/204/400/404/405 across handler; CT asserts each code |
| R9 | Validation: title and author required | ✓ implemented | `src/books_validate.erl` `string_field/4` (missing/null/blank/wrong-type → 400); CT `create_book_missing_title`/`missing_author`/`blank_title` |
| R10 | GET /health health check | ✓ implemented | `to_json/2` health → `{"status":"ok"}`; CT `health_check` |
| R11 | README with setup and run instructions | ✓ implemented | `README.md` — Requirements/Setup/Run (`rebar3 compile`, `rebar3 shell`), config, endpoint docs with curl |
| R12 | At least 3 unit/integration tests | ✓ implemented | 50 tests (20 validate EUnit + 11 store EUnit + 19 CT HTTP suite); `test_coverage=1.0` |

No prompt-factor requirements: `prompts/neutral.md` prescribes no methodology and only asks for tests (already R12).

## Build & Test

Build/test were **not re-run** — mechanical scores were read from `scores.json` (inline-gate output), per the evaluate-run skill.

```text
scores.json: test_coverage=1.0  code_quality=1.0  defect_rate=1.0
             maintainability=0.805  idiomatic=0.8  token_efficiency=0.0
# test_coverage=1.0 ⇒ rebar3 compile + rebar3 eunit + rebar3 ct all passed
```

Agent's own verification log (`_agent_stdout.log`) corroborates: `rebar3 compile` clean,
`rebar3 eunit` 31/31, `rebar3 ct` 19/19, manual curl check of health/create/get.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only, src/) | 753 |
| Lines of code (tests, test/) | 574 |
| Files (src + test) | 9 |
| Dependencies | 2 (cowboy 2.21.0, jsx 3.1.0) |
| Tests total | 50 |
| Tests effective | 50 |
| Skip ratio | 0% |
| Build duration | not re-measured (read from scores.json) |

## Architecture (inline — run-summary skill unavailable)

Standard OTP application `books`:
- `books_app` / `books_sup` — app + supervisor; `books_store:init/0` bootstraps Mnesia (schema → start → table → ID-counter sync) before the Cowboy listener starts under `one_for_one`.
- `books_handler` — single `cowboy_rest` handler dispatched on three routes (`/health`, `/books`, `/books/:id`) with a `kind` in state; implements method negotiation, malformed-id 400, JSON body read/decode, and per-route CRUD.
- `books_store` — Mnesia `disc_copies` persistence; dense integer IDs from an atomic ETS counter (re-synced on init, never reused after delete); all writes transactional.
- `books_validate` — pure validation/normalisation of the JSON payload (required title/author, optional integer year, optional isbn) with human-readable error messages.

## Findings

Full list in `findings.jsonl` (no critical/high/medium):

1. [low] `get/1` uses `mnesia:dirty_read` while every other read/write is transactional — minor consistency nit (`src/books_store.erl` `get/1`).
2. [info] `GET /health` returns a static `ok` without probing Mnesia (`src/books_handler.erl` `to_json/2` health clause).

Note: `_agent_stdout.log` reports one failed scratch write to `/tmp/t1.erl` (a probe file
outside the workspace, refused by the sandbox). It did not affect any deliverable — all
workspace files landed and every test passes.

## Reproduce

```bash
cd "experiments/adrianco/experiment-100-qwen4-35b/rest-api-crud-llamacpp-wall120/runs/agent=hermes-local_language=erlang_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                 # mechanical scores (build+test+lint already run)
rebar3 compile                  # (optional) clean build
rebar3 eunit                    # (optional) 31/31
rebar3 ct                       # (optional) 19/19
```
