# Evaluation: agent=codex effort=low language=elixir model=gpt-6.3-astra prompt=neutral · rep 1

## Summary

- **Factors:** language=elixir, agent=codex, model=gpt-6.3-astra, prompt=neutral, effort=low, framework=unknown
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list from `REQUIREMENTS.json`)
- **Tests:** 5 passed / 0 failed / 0 skipped (5 effective) — from `test_coverage=1.0`
- **Build:** pass — not re-run (scores from `scores.json`)
- **Lint:** pass — `code_quality=0.8889` from `scores.json`
- **Architecture:** `run-summary` skill unavailable in this environment; see inline notes below
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 3 info)

A clean, idiomatic Plug/Bandit REST service backed by Erlang DETS (an embedded disk-based store, which TASK.md explicitly permits as a "language-equivalent embedded DB"). All five CRUD routes, the author filter, validation, and `/health` are present and exercised by tests, including a durability test that reopens the database. No requirement is unmet. The only deviation is cosmetic: validation failures return **422** where the requirement's `how_to_verify` parenthetically names 400 — a semantically appropriate choice that TASK.md does not forbid.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `lib/router.ex:16` → `write(:create)`; `lib/books.ex:54` `{:create, attrs}` with `Map.take ~w(title author year isbn)`; test `lifecycle` |
| R2 | GET /books lists all | ✓ implemented | `lib/router.ex:11`; `lib/books.ex:38` `:dets.foldl`; test `filter` asserts `[_, _]` |
| R3 | GET /books supports ?author= filter | ✓ implemented | `lib/router.ex:12` reads query param; `lib/books.ex:42` filters by `author`; test `filter` asserts `[^b]` |
| R4 | GET /books/{id} single (404 if absent) | ✓ implemented | `lib/router.ex:20`; `:missing`→404 at `lib/router.ex:77`; test `lifecycle` asserts 404 after delete |
| R5 | PUT /books/{id} updates | ✓ implemented | `lib/router.ex:24`; `lib/books.ex:74` `Map.merge`; test `lifecycle` asserts edited fields |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `lib/router.ex:28`; `lib/books.ex:69` `:dets.delete`; test `lifecycle` |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `lib/books.ex:25` `:dets.open_file`; durability test `test/books_test.exs:44` survives reopen |
| R8 | JSON responses + appropriate status codes | ✓ implemented | `lib/router.ex:80` JSON helper; 201/200/404/422/400/413 across routes |
| R9 | Validation: title + author required | ✓ implemented | `lib/router.ex:66` `valid?`; test `validation` asserts 422 for `{title}`, `{author}`, blank title (see low finding re 422 vs 400) |
| R10 | GET /health | ✓ implemented | `lib/router.ex:7`; test `health` asserts `{200, %{"status" => "ok"}}` |
| R11 | README with setup + run instructions | ✓ implemented | `README.md` — `mix deps.get` / `mix test` / `mix run`, curl examples, status-code docs |
| R12 | ≥3 unit/integration tests | ✓ implemented | 5 tests in `test/books_test.exs`; `test_coverage=1.0` |

No prompt-factor requirements: `prompts/neutral.md` prescribes no methodology beyond "include tests" (already R12), so the `P*` list is empty.

## Build & Test

Build/test were **not re-run** — stored mechanical scores from this run's inline gate are authoritative:

```text
scores.json
{"code_quality": 0.8889, "token_efficiency": 0.0, "test_coverage": 1.0,
 "defect_rate": 1.0, "maintainability": 0.7952, "idiomatic": 0.6}
```

`test_coverage=1.0` ⇒ `mix` built the project and all 5 tests passed. `defect_rate=1.0` ⇒ build+test succeeded. No skipped/disabled tests (`grep` for `@tag :skip` / `@moduletag :skip` found none).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 169 (`lib/books.ex` 86 + `lib/router.ex` 83) |
| Lines of code (tests) | 51 |
| Files (excl. build artifacts) | 15 |
| Dependencies | 2 direct (`bandit`, `plug`); 8 locked |
| Tests total | 5 |
| Tests effective | 5 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

Top items by severity (full list in `findings.jsonl`):

1. [low] R9 — validation returns **422**, not the 400 named in `REQUIREMENTS.json` how_to_verify. Semantically appropriate; TASK.md only asks for "appropriate HTTP status codes". Invalid JSON *does* return 400. No action needed.
2. [info] Durability test reopens the DETS DB and asserts data survives — directly verifies R7.
3. [info] Request body size limit with 413 response (`lib/router.ex:44,61`).
4. [info] Embedded store is Erlang DETS, not SQLite — explicitly allowed by R7.

## Reproduce

```bash
cd "experiments/adrianco/experiment-115-gpt63-astra/rest-api-crud/runs/agent=codex_effort=low_language=elixir_model=gpt-6.3-astra_prompt=neutral/rep1"
cat scores.json                                   # stored build/test/lint scores (not re-run)
cat ../../../REQUIREMENTS.json                    # pinned 12-item checklist
grep -rnE "@tag :skip|@moduletag :skip" lib test  # skipped-test scan (none)
grep -rcE "^\s*test " test/books_test.exs         # test count (5)
```
