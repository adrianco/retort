# Evaluation: rest-api-crud · csharp / llamacpp-Qwen4-35B-A3B / q4cpp / neutral · rep 1

## Summary

- **Factors:** language=csharp, model=llamacpp/Qwen4-35B-A3B, agent=hermes-local, stack=q4cpp, prompt=neutral, effort=default
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list `REQUIREMENTS.json`)
- **Tests:** 29 passed / 0 failed / 0 skipped (29 effective)
- **Build:** pass (from scores.json: `defect_rate=1.0`; `dotnet build` 0 warnings/0 errors per `_agent_stdout.log`)
- **Lint:** pass — `code_quality=1.0` (scores.json)
- **Architecture:** see `summary/index.md`
- **Findings:** 2 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 1 info)

Scores read from `scores.json` (inline gate; not re-run per evaluate-run step 2): `code_quality=1.0`, `test_coverage=0.968`, `defect_rate=1.0`, `maintainability=0.5136`, `idiomatic=0.88`, `token_efficiency=0.0081`.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `Program.cs:39`, `BookRepository.cs:110 CreateAsync`; test `CreateBook_Returns201...` |
| R2 | GET /books lists all books | ✓ implemented | `Program.cs:53`, `BookRepository.cs:74 GetAllAsync`; test `ListBooks_ReturnsAllBooksOrderedById` |
| R3 | GET /books ?author= filter | ✓ implemented | `BookRepository.cs:80-85` (case-insensitive LIKE); tests `ListBooks_AuthorFilter...` |
| R4 | GET /books/{id} single book (404 if absent) | ✓ implemented | `Program.cs:60`, `GetByIdAsync`; tests `GetBookById_ReturnsTheBook`, `..._MissingId_Returns404` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `Program.cs:68`, `BookRepository.cs:130 UpdateAsync`; test `UpdateBook_Returns200AndPersistsChanges` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `Program.cs:84`, `DeleteAsync`; test `DeleteBook_Returns204AndRemovesTheBook` |
| R7 | Data in SQLite / embedded DB | ✓ implemented | `BookRepository.cs:2` Microsoft.Data.Sqlite, `:54` CREATE TABLE; config `BookApi:DatabasePath` |
| R8 | JSON responses + correct status codes | ✓ implemented | `Program.cs` Results.Json/Created/NoContent, 201/200/404/400/204/503; asserted across HTTP tests |
| R9 | Validation: title and author required | ✓ implemented | `Program.cs:94 ValidateBookInput`; tests `CreateBook_WithoutTitle/WithoutAuthor/WithBlankTitleOrAuthor` |
| R10 | GET /health endpoint | ✓ implemented | `Program.cs:24`; test `Health_Returns200WithHealthyStatus` |
| R11 | README with setup/run instructions | ✓ implemented | `README.md` (Run, Test, API reference, Examples sections) |
| R12 | >= 3 unit/integration tests | ✓ implemented | 29 `[Fact]` tests, all passing (test_coverage=0.968 > 0) |

No prompt-factor requirements: `prompts/neutral.md` prescribes no methodology beyond "include tests" (already R12).

## Build & Test

Not re-run (evaluate-run step 2 — stored scores authoritative). Evidence from `_agent_stdout.log`:

```text
dotnet build: succeeded, 0 warnings, 0 errors
dotnet test: Passed! Failed: 0, Passed: 29, Total: 29 (~300 ms)
```

`scores.json`: `defect_rate=1.0` (build+test succeeded), `code_quality=1.0`. No skipped/disabled tests (grep for `Skip=`/`Fact(Skip` = 0).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only, .cs ex. bin/obj) | 778 |
| Files (source, ex. bin/obj) | 11 |
| Tests total | 29 |
| Tests effective | 29 |
| Skip ratio | 0% |
| API calls (agent turns) | 29 |
| Tokens total | 1,493,255 (incl. aux) |
| Build/test | pass (not re-run) |

## Findings

Full list in `findings.jsonl` (none at/above medium):

1. [low] Route constraint `{id:int}` narrower than `long` handler param — `Program.cs:60,68,84`
2. [info] 29 tests delivered vs 3 required (enhancement)

## Reproduce

```bash
cd "experiments/adrianco/experiment-102-metaharness-timebudget/rest-api-crud/runs/agent=hermes-local_effort=default_language=csharp_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                 # stored mechanical scores (do not re-run build/test)
cat _agent_stdout.log           # agent's own build/test transcript
grep -rcE "\[Fact\]" BookApi.Tests --include="*.cs"
dotnet test                     # optional, only if verifying from scratch
```
