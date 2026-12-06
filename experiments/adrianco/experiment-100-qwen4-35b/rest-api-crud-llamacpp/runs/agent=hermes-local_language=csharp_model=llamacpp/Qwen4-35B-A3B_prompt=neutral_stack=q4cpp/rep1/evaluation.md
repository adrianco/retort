# Evaluation: csharp · hermes-local · llamacpp/Qwen4-35B-A3B · neutral · q4cpp · rep 1

## Summary

- **Factors:** language=csharp, agent=hermes-local, model=llamacpp/Qwen4-35B-A3B, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list in `REQUIREMENTS.json`)
- **Tests:** 21 passed / 0 failed / 0 skipped (21 effective)
- **Build:** pass (not re-run — `dotnet build` succeeded 0/0 per `_agent_stdout.log`; test_coverage=0.9795 from `scores.json` confirms build+tests ran)
- **Lint:** pass — code_quality=1.0 from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 2 info)

The neutral prompt factor prescribes no methodology and adds no checkable requirement beyond "include tests" (already R12), so there are no `P*` requirements. Scores read from `scores.json` (inline-gate run; no row in `retort.db` yet) per the evaluate-run skill — build/test/lint were not re-run.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `Program.cs:27` MapPost → `BookRepository.Create`; 201 + Location |
| R2 | GET /books lists all books | ✓ implemented | `Program.cs:40` MapGet → `GetAll`; `BooksApiTests.ListBooks_ReturnsAllBooks` |
| R3 | GET /books ?author= filter | ✓ implemented | `BookRepository.GetAll` LIKE filter (escaped, case-insensitive); `ListBooks_AuthorFilter_MatchesCaseInsensitively` |
| R4 | GET /books/{id} single book / 404 | ✓ implemented | `Program.cs:46` MapGet `{id:long}`; returns NotFound when null |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `Program.cs:55` MapPut → `BookRepository.Update`; `UpdateBook_ReplacesFieldsAndPersists` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `Program.cs:66` MapDelete → `Delete`; 204 / 404 |
| R7 | Data stored in SQLite | ✓ implemented | `BookRepository` uses Microsoft.Data.Sqlite; `Books` table created in `Initialize()` |
| R8 | JSON responses + appropriate status codes | ✓ implemented | Results.Created/Ok/NotFound/BadRequest/NoContent/Json across all routes |
| R9 | Input validation: title & author required | ✓ implemented | `BookInput.Validate()` rejects null/whitespace; 400 on POST/PUT |
| R10 | GET /health | ✓ implemented | `Program.cs:18` MapGet /health → `Ping()`; 200 healthy / 503 unhealthy |
| R11 | README with setup & run instructions | ✓ implemented | `README.md` has Setup/run, Running the tests, API reference sections |
| R12 | ≥3 unit/integration tests | ✓ implemented | 21 tests (16 integration + 5 unit); all pass, 0 skipped |

## Build & Test

Not re-run (compiled .NET project; scores already computed). Evidence:

```text
dotnet build: succeeded, 0 warnings, 0 errors        (_agent_stdout.log)
dotnet test:  21/21 passed                           (_agent_stdout.log)
scores.json:  test_coverage=0.9795  code_quality=1.0  defect_rate=1.0
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source + tests, .cs) | 684 |
| Files (source, excl. build/log artifacts) | 17 |
| Dependencies (NuGet PackageReferences) | 6 (1 app + 5 test) |
| Tests total | 21 |
| Tests effective | 21 |
| Skip ratio | 0% |
| test_coverage (scores.json) | 0.9795 |
| code_quality | 1.0 |
| maintainability | 0.863 |
| idiomatic | 0.8 |

## Findings

Top findings (full list in `findings.jsonl`):

1. [low] README project layout lists `BookApi.sln` but the file is `BookApi.slnx` — `README.md:25`
2. [info] POST /books fully implemented with 201 + Location
3. [info] 21 tests, all passing, zero skipped — well beyond the 3-test minimum

## Reproduce

```bash
cd "experiments/adrianco/experiment-100-qwen4-35b/rest-api-crud-llamacpp/runs/agent=hermes-local_language=csharp_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                 # stored mechanical scores (do not re-run build/test)
cat REQUIREMENTS.json           # pinned 12-requirement checklist (one level up x4)
find . -name '*.cs' -not -path '*/bin/*' -not -path '*/obj/*' | xargs wc -l
grep -rcE '\[Fact\]|\[Theory\]' tests/BookApi.Tests/*.cs
# To verify locally (optional, slow): dotnet test
```
