# Evaluation: agent=hermes-local language=csharp model=llamacpp/Qwen4-35B-A3B prompt=neutral stack=q4cpp · rep 2

## Summary

- **Factors:** language=csharp, model=llamacpp/Qwen4-35B-A3B, agent=hermes-local, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 25 passed / 0 failed / 0 skipped (25 effective)
- **Build:** pass — from `scores.json` `defect_rate=1.0` (build + tests succeeded; not re-run)
- **Lint:** pass — `code_quality=1.0` from `scores.json`; agent reported 0 warnings / 0 errors
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 4 info)

Mechanical scores read from `{run_dir}/scores.json` (inline gate; no DB row yet): `test_coverage=0.9744`, `code_quality=1.0`, `defect_rate=1.0`, `maintainability=0.538`, `idiomatic=0.72`, `token_efficiency=0.0166`. Build/test/lint were NOT re-run per skill policy.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `Program.cs:36-51` MapPost → `BookRepository.Create`; test `CreateBook_Returns201WithLocationAndSerializedBook` |
| R2 | GET /books lists all books | ✓ implemented | `Program.cs:53-54` → `GetAll(null)`; test `ListBooks_ReturnsAllCreatedBooks` |
| R3 | GET /books supports ?author= filter | ✓ implemented | `BookRepository.cs:86-95` case-insensitive LIKE; tests `ListBooks_AuthorFilter_MatchesCaseInsensitiveSubstring`, `GetAll_AuthorFilter_...` |
| R4 | GET /books/{id} returns one book (404 if absent) | ✓ implemented | `Program.cs:56-62`; tests `GetBook_ByExistingId_...`, `GetBook_UnknownId_Returns404WithError` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `Program.cs:64-82` → `BookRepository.Update`; test `UpdateBook_Returns200AndPersistsChanges` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `Program.cs:84-87` → `Delete`; tests `DeleteBook_Returns204AndBookIsGone`, `DeleteBook_Twice_...` |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `BookRepository.cs` uses `Microsoft.Data.Sqlite`; schema `CREATE TABLE IF NOT EXISTS Books` (`:42-56`) |
| R8 | JSON responses with appropriate HTTP status codes | ✓ implemented | `Results.Created/Ok/NotFound/BadRequest/NoContent` + 503 on health (`Program.cs:21-87`) |
| R9 | Input validation: title and author required | ✓ implemented | `Program.cs:91-104` `Validate()`; tests `CreateBook_MissingTitle/MissingAuthor/WhitespaceTitle_Returns400` |
| R10 | GET /health health-check | ✓ implemented | `Program.cs:21-34`; test `Health_Returns200WithHealthyStatus` |
| R11 | README.md with setup and run instructions | ✓ implemented | `README.md` — setup, run, config, endpoint table, curl examples |
| R12 | At least 3 unit/integration tests | ✓ implemented | 25 tests (20 integration + 5 repository), `test_coverage=0.9744` |

No prompt-factor requirements: `prompts/neutral.md` is methodology-neutral and adds nothing beyond R12.

## Build & Test

```text
# Not re-run (per evaluate-run policy). Mechanical scores from scores.json:
defect_rate   = 1.0      # build + tests succeeded
test_coverage = 0.9744   # tests executed and passed
code_quality  = 1.0      # lint/quality
```

```text
# Agent-reported (dotnet test): 25/25 passed in ~0.3s; dotnet build 0 warnings, 0 errors
# Test methods (grep): 20 [Fact]/[Theory] in BookApiIntegrationTests.cs + 5 in BookRepositoryTests.cs
# Skips: none (grep for Skip= / [Fact(Skip]) found 0
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source + tests, .cs) | 708 |
| Files (excl. bin/obj) | 11 |
| Dependencies | ASP.NET Core (framework) + Microsoft.Data.Sqlite; xUnit + Microsoft.AspNetCore.Mvc.Testing (tests) |
| Tests total | 25 |
| Tests effective | 25 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |
| Tokens (total incl. aux) | 682,699 over 18 API calls |

## Findings

Top findings (full list in `findings.jsonl`) — all informational; no defects:

1. [info] Health endpoint returns 503 when the DB is unreachable (beyond R10)
2. [info] Validation and error handling beyond the spec (whitespace rejection, `{id:int}` constraint, 404 bodies)
3. [info] 25 tests with per-test isolated SQLite databases (far exceeds R12)
4. [info] PUT is a full replacement (omitted optional fields cleared) — documented

## Reproduce

```bash
cd "/Users/adriancockcroft/code/retort/experiments/adrianco/experiment-100-qwen4-35b/rest-api-crud-llamacpp-deepen/runs/agent=hermes-local_language=csharp_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp/rep2"
cat scores.json                                   # mechanical scores (build/test/lint not re-run)
cat ../../../../REQUIREMENTS.json                 # pinned 12-requirement checklist
grep -rEc "\[Fact\]|\[Theory\]" BookApi.Tests/*.cs  # test counts
grep -rEn "Skip\s*=|\[Fact\(Skip" BookApi.Tests/*.cs # skip detection (none)
# Optional full re-run: dotnet test
```
