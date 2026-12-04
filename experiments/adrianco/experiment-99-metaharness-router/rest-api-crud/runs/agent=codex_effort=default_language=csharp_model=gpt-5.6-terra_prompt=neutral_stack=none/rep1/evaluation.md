# Evaluation: rest-api-crud · agent=codex, model=gpt-5.6-terra, prompt=neutral, stack=none · rep 1

## Summary

- **Factors:** language=csharp, agent=codex, model=gpt-5.6-terra, effort=default, prompt=neutral, stack=none
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 5 passed / 0 failed / 0 skipped (5 effective)
- **Build:** pass — from `test_coverage=1.0` in `scores.json`/retort scorer
- **Lint:** pass — `code_quality=1.0` in `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 2 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 2 info)

## Requirements

Checklist is the pinned `rest-api-crud/REQUIREMENTS.json` (R1–R12), used verbatim.

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `Program.cs:18-27` maps DTO→`Book`, persists, returns 201 |
| R2 | GET /books lists all books | ✓ implemented | `Program.cs:29-36` returns ordered list |
| R3 | GET /books supports ?author= filter | ✓ implemented | `Program.cs:32-33` filters `Where(Author == author)`; test `BooksApiTests.cs:41` |
| R4 | GET /books/{id} returns single book | ✓ implemented | `Program.cs:38-42` returns book or `NotFound()` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `Program.cs:44-58` validates, updates, 404 if absent |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `Program.cs:60-68` removes, returns 204; test `BooksApiTests.cs:67` |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | EF Core Sqlite pkg in `.csproj`; `Program.cs:7` `UseSqlite`; `BookDbContext.cs` |
| R8 | JSON responses with appropriate HTTP status codes | ✓ implemented | `Results.Created/Ok/NotFound/NoContent/ValidationProblem` across handlers |
| R9 | Validation: title and author required | ✓ implemented | `Program.cs:72-78` `Validate()` → 400; test `BooksApiTests.cs:53` |
| R10 | GET /health health check | ✓ implemented | `Program.cs:16` returns `{status:"healthy"}`; test `BooksApiTests.cs:20` |
| R11 | README with setup/run instructions | ✓ implemented | `README.md` — run, endpoints, test sections |
| R12 | At least 3 unit/integration tests | ✓ implemented | 5 `[Fact]` tests in `BooksApiTests.cs` |

Enhancements beyond spec (not deductions): DTO/entity separation, `AsNoTracking()` reads, `{id:int}` route constraints, author index, per-test temp SQLite DB isolation.

## Build & Test

Build/test were **not re-run** — stored mechanical scores were used per the skill.

```text
scores.json
code_quality=1.0  test_coverage=1.0  defect_rate=1.0
maintainability=0.4986  idiomatic=0.8  token_efficiency=0.00424
```

`test_coverage=1.0` ⇒ build succeeded and all tests passed. Agent stdout shows `Build succeeded`. (Note: the agent's own in-sandbox `dotnet test` invocation was rejected by the harness sandbox for an `rm -f`-style cleanup command in its wrapper — see `_agent_stderr.log` — but retort's scorer ran the toolchain independently and recorded a passing result; this is a harness-wrapper note, not a code defect.)

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only, .cs) | 221 |
| Files (excl. bin/obj/.dotnet-cli) | 19 |
| Dependencies (NuGet package refs) | 5 (1 app: EF Core Sqlite; 4 test) |
| Tests total | 5 |
| Tests effective | 5 |
| Skip ratio | 0% |
| Build duration | not re-run (stored score) |

## Findings

Top findings (full list in `findings.jsonl`) — no defects; info-level only:

1. [info] Idiomatic minimal-API layering beyond spec (DTO/entity split, `AsNoTracking()`, route constraints)
2. [info] Schema created via `Database.EnsureCreated()` rather than migrations (acceptable for this task)

## Reproduce

```bash
cd "experiments/adrianco/experiment-99-metaharness-router/rest-api-crud/runs/agent=codex_effort=default_language=csharp_model=gpt-5.6-terra_prompt=neutral_stack=none/rep1"
cat scores.json                     # stored mechanical scores (build/test/lint)
cat ../../REQUIREMENTS.json         # pinned R1–R12 checklist
grep -rnE "Skip\s*=|\[Fact\(Skip" BookCollection.Api.Tests   # skip detection (none)
# Optional full rebuild (NOT required — scores are stored):
#   dotnet test BookCollection.sln
```
