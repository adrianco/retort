# Evaluation: agent=hermes-local language=csharp model=llamacpp/Qwen4-35B-A3B prompt=neutral stack=q4cpp · rep 1

## Summary

- **Factors:** language=csharp, model=llamacpp/Qwen4-35B-A3B, agent=hermes-local, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 24 passed / 0 failed / 0 skipped (24 effective)
- **Build:** pass — `dotnet build` succeeded, 0 warnings (scores.json `defect_rate`=1.0)
- **Lint:** pass — scores.json `code_quality`=1.0
- **Architecture:** see `summary/index.md`
- **Findings:** 1 item in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 1 info)

The neutral prompt factor (`prompts/neutral.md`) prescribes no methodology and adds no checkable requirement beyond "include tests" (already R12), so there are no `P*` requirements.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `BookApi/Program.cs:37-47` → `BookRepository.CreateAsync` (`Data/BookRepository.cs:54`); test `PostBook_Returns201WithLocationAndBody` |
| R2 | GET /books lists all books | ✓ implemented | `Program.cs:34-35` → `GetAllAsync` (`Data/BookRepository.cs:73`); test `GetBooks_ReturnsAllCreatedBooks` |
| R3 | GET /books supports ?author= filter | ✓ implemented | `Program.cs:34` (`string? author`), `Data/BookRepository.cs:79-83`; test `GetBooks_AuthorFilter_MatchesCaseInsensitively` |
| R4 | GET /books/{id} returns a single book (404 if absent) | ✓ implemented | `Program.cs:49-55` (404 at :53); tests `GetBookById_ExistingBook_Returns200`, `_UnknownId_Returns404` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `Program.cs:57-69` → `UpdateAsync` (`Data/BookRepository.cs:109`); test `PutBook_UpdatesAndPersistsChanges` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `Program.cs:71-74` → `DeleteAsync` (`Data/BookRepository.cs:125`); tests `DeleteBook_RemovesBook`, `_Twice_SecondDeleteReturns404` |
| R7 | Data stored in SQLite | ✓ implemented | `Data/BookRepository.cs` uses `Microsoft.Data.Sqlite`, on-disk `books.db`; `Program.cs:19` initializes schema |
| R8 | JSON responses with appropriate HTTP status codes | ✓ implemented | `Results.Created`/`Ok`/`NoContent`/`BadRequest`/`NotFound`/`Json` — 201+Location, 200, 204, 400, 404, 503 across `Program.cs:21-74` |
| R9 | Validation: title and author required | ✓ implemented | `ValidateBook` `Program.cs:78-84`; tests `PostBook_MissingTitle/MissingAuthor/WhitespaceTitle_Returns400` |
| R10 | GET /health health-check | ✓ implemented | `Program.cs:21-32` → `CheckHealthAsync` (`Data/BookRepository.cs:136`); test `Health_ReturnsOkWithHealthyStatus` |
| R11 | README.md with setup and run instructions | ✓ implemented | `README.md` — SDK requirement, `dotnet build`/`run`, endpoint table, DB-path config, examples |
| R12 | At least 3 unit/integration tests | ✓ implemented | 24 `[Fact]` tests (19 HTTP + 5 repository); `test_coverage` > 0 |

## Build & Test

```text
dotnet build
Build succeeded — 0 warnings / 0 errors  (scores.json defect_rate=1.0, code_quality=1.0)
```

```text
dotnet test
24/24 passed  (19 HTTP integration tests + 5 repository unit tests), 0 failed, 0 skipped
```

Build/test not re-run — scores read from `scores.json` (`defect_rate`=1.0 ⇒ build+tests succeeded) and corroborated by the agent's recorded `dotnet test` result (`_agent_stdout.log`). No skipped/disabled tests found (`grep` over `BookApi.Tests/*.cs`).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source + tests, .cs) | 701 |
| Files (source + tests, excl. bin/obj) | 12 |
| Dependencies | ASP.NET Core (framework) + Microsoft.Data.Sqlite; test: xUnit + Microsoft.AspNetCore.Mvc.Testing |
| Tests total | 24 |
| Tests effective | 24 |
| Skip ratio | 0% |
| Build duration | not re-run (read from scores) |

Stored scores (`scores.json`): code_quality=1.0, test_coverage=0.9659, defect_rate=1.0, maintainability=0.552, idiomatic=0.88, token_efficiency=0.0079.

## Findings

Top findings (full list in `findings.jsonl`):

1. [info] Author filter is a case-insensitive substring match — beyond the under-specified `?author=` requirement, documented in README. No action needed.

No correctness, build, test, or requirement-coverage defects found. This is a clean, idiomatic implementation with strong test isolation.

## Reproduce

```bash
cd "experiments/adrianco/experiment-100-qwen4-35b/rest-api-crud-llamacpp-deepen/runs/agent=hermes-local_language=csharp_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                                      # stored mechanical scores (no re-run)
grep -rc "\[Fact\]" BookApi.Tests/*.cs               # 24 tests
grep -rniE "Skip|\[Ignore\]" BookApi.Tests           # 0 skips
# optional full re-run:
dotnet test
```
