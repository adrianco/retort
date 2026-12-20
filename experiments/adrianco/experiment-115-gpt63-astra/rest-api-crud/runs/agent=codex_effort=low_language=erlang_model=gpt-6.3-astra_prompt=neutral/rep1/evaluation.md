# Evaluation: agent=codex effort=low language=erlang model=gpt-6.3-astra prompt=neutral · rep 1

## Summary

- **Factors:** language=erlang, agent=codex, model=gpt-6.3-astra, prompt=neutral, effort=low, framework=unknown
- **Status:** ok — clean pass (succeeded=true in `_meta.json`)
- **Requirements:** 12/12 implemented, 0 partial, 0 missing
- **Tests:** 5 passed / 0 failed / 0 skipped (5 effective)
- **Build:** pass — from `scores.json` test_coverage=1.0 (build + tests ran green; not re-run)
- **Lint:** pass — code_quality=0.956 from `scores.json`
- **Architecture:** run-summary skill unavailable; single-module design summarized inline below
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 2 info)

Scores (from `scores.json`, not recomputed): test_coverage=1.0, defect_rate=1.0,
code_quality=0.956, maintainability=0.602, idiomatic=0.35, token_efficiency=0.0.

## Requirements

Pinned checklist from `rest-api-crud/REQUIREMENTS.json` (R1–R12, fixed denominator).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `books.erl:88-94` route('POST',"/books") validates + dets:insert |
| R2 | GET /books lists all books | ✓ implemented | `books.erl:82-87` dets:foldl, returns sorted list |
| R3 | GET /books ?author= filter | ✓ implemented | `books.erl:83-86` filters by `author` query param; tested `books_tests.erl:83` |
| R4 | GET /books/{id} single book (404 if absent) | ✓ implemented | `books.erl:107` item('GET'); 404 at `books.erl:99-100` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `books.erl:108-112` item('PUT') merges + persists |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `books.erl:113-116` item('DELETE') dets:delete |
| R7 | Data in SQLite / embedded DB | ✓ implemented | `books.erl:15` dets:open_file — disk-based embedded DB, persists across restart (tested `books_tests.erl:50-57`) |
| R8 | JSON responses + appropriate status codes | ✓ implemented | `books.erl:51` json:encode; 200/201/400/404/405/413/500 |
| R9 | Validation: title and author required | ✓ implemented | `books.erl:119-133` validate/2 rejects blank/missing → 400; tested `books_tests.erl:62-65` |
| R10 | GET /health | ✓ implemented | `books.erl:81` returns `{200,#{status=>ok}}`; tested `books_tests.erl:6` |
| R11 | README with setup + run instructions | ✓ implemented | `README.md:1-45` install, run, API examples, test commands |
| R12 | ≥3 unit/integration tests | ✓ implemented | `books_tests.erl` 4 generators (health/validation/crud/filter) + persistence_test; test_coverage=1.0 |

## Build & Test

Not re-run — stored scores used per skill (compiled-language re-run is the slow,
duplicative step). From `scores.json`:

```text
test_coverage = 1.0   # build + all tests passed
defect_rate   = 1.0   # build+test succeeded
code_quality  = 0.956
```

Test entry points (`README.md:35-45`): default mode exercises the request handler
and dets persistence directly; `-DHTTP` mode additionally drives the real loopback
HTTP server. `_agent_stderr.log` shows codex approval-request rejections during the
run, but the run still completed green, so they were not fatal.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source: books.erl + books_tests.erl) | 220 |
| Files (source) | 4 (books.erl, books_tests.erl, README.md, rebar.lock) |
| Dependencies | 0 external (OTP stdlib only: gen_tcp, dets, json, inets/eunit) |
| Tests total | 5 |
| Tests effective | 5 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

Full list in `findings.jsonl`:

1. [low] HTTP serving layer untested by default test run — `serve/2`/`headers/3`/`accept/2` only run with `-DHTTP`
2. [info] Returns HTTP codes beyond spec (405, 413, 500) — robustness enhancement
3. [info] Low idiomatic score (0.35) — dense single-module style; no conformance impact

## Reproduce

```bash
cd "experiments/adrianco/experiment-115-gpt63-astra/rest-api-crud/runs/agent=codex_effort=low_language=erlang_model=gpt-6.3-astra_prompt=neutral/rep1"
cat scores.json _meta.json            # stored scores + succeeded flag
cat ../../../REQUIREMENTS.json          # pinned R1–R12 checklist
# Optional, to re-verify (not required — scores are stored):
erlc -Werror books.erl books_tests.erl
erl -noshell -eval 'halt(case eunit:test(books_tests,[verbose]) of ok -> 0; _ -> 1 end).'
```
