# Evaluation: csharp · llamacpp/Qwen4-35B-A3B · q4cpp · rep 1

## Summary

- **Factors:** language=csharp, agent=hermes-local, model=llamacpp/Qwen4-35B-A3B, prompt=neutral, stack=q4cpp, effort=default
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 33 passed / 0 failed / 0 skipped (33 effective)
- **Build:** pass (test_coverage=1.0, defect_rate=1.0 from `scores.json`)
- **Lint:** pass (code_quality=1.0 from `scores.json`; build reported 0 warnings)
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `Program.cs:61` MapPost → `BookRepository.Create`; `BooksApiTests.cs:43` returns 201 |
| R2 | GET /books lists all books | ✓ implemented | `Program.cs:52` MapGet /books → `GetAll`; `BooksApiTests.cs:122` |
| R3 | GET /books ?author= filter | ✓ implemented | `BookRepository.cs:106` LIKE substring; `BooksApiTests.cs:136` case-insensitive match |
| R4 | GET /books/{id} single book (404 if absent) | ✓ implemented | `Program.cs:56` MapGet /books/{id:int}; `BooksApiTests.cs:160`+`:171` 200/404 |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `Program.cs:72` MapPut → `Update`; `BooksApiTests.cs:188` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `Program.cs:87` MapDelete → `Delete`; `BooksApiTests.cs:238` 204 then 404 |
| R7 | Data stored in SQLite | ✓ implemented | `BookRepository.cs` Microsoft.Data.Sqlite, `CREATE TABLE Books`, file-backed |
| R8 | JSON responses + appropriate status codes | ✓ implemented | 201+Location / 200 / 204 / 400 / 404 throughout `Program.cs`; asserted across tests |
| R9 | Validation: title and author required | ✓ implemented | `Program.cs:22` ValidateBookInput; `BooksApiTests.cs:74`+`:85` 400 on missing title/author |
| R10 | GET /health health check | ✓ implemented | `Program.cs:38` MapGet /health; `HealthCheckTests.cs` 200 healthy + 503 degraded |
| R11 | README.md with setup/run instructions | ✓ implemented | `README.md` — features, project layout, setup/run, endpoint table, curl examples |
| R12 | At least 3 unit/integration tests | ✓ implemented | 33 `[Fact]` tests across 3 classes; test_coverage=1.0 |

## Build & Test

Mechanical scores read from `scores.json` (gate ran inline during `retort run`); build/test not re-run per skill policy.

```text
scores.json: {"code_quality": 1.0, "test_coverage": 1.0, "defect_rate": 1.0,
              "maintainability": 0.5469, "idiomatic": 0.88, "token_efficiency": 0.0067}
```

```text
dotnet build: succeeded, 0 warnings, 0 errors   (from _agent_stdout.log)
dotnet test:  33/33 passed (~0.5 s)             (from _agent_stdout.log)
test_coverage=1.0 ⇒ build + all tests passed
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source .cs only, excl obj/bin) | 833 |
| Files (.cs, excl obj/bin) | 7 |
| Dependencies (NuGet PackageReference) | 6 (1 app + 5 test) |
| Tests total | 33 |
| Tests effective | 33 |
| Skip ratio | 0% |
| Build | pass (0 warnings) |
| Agent API calls / total tokens | 18 / ~1.85M (cost unknown — local model) |

## Findings

All 3 findings are info-level enhancements beyond spec (full list in `findings.jsonl`):

1. [info] E1 — Health endpoint has a tested 503 degraded-DB path beyond the basic health check (R10).
2. [info] E2 — 33 tests vs. the R12 minimum of 3, with substantial edge-case coverage.
3. [info] E3 — Author filter uses case-insensitive substring matching rather than exact equality.

No correctness, build, test, skip, lint, or security issues were found.

## Reproduce

```bash
cd "/Users/adriancockcroft/code/retort/experiments/adrianco/experiment-104-metaharness-mtp/rest-api-crud/runs/agent=hermes-local_effort=default_language=csharp_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                                   # mechanical scores (gate)
cat ../../../../REQUIREMENTS.json                 # pinned 12-requirement checklist
grep -rEc "\[Fact\]|\[Theory\]" BookApi.Tests/*.cs  # 33 tests
grep -rEn "Skip\s*=|\[Ignore\]" BookApi.Tests/*.cs | wc -l   # 0 skips
# Build/test NOT re-run — scores.json is authoritative per evaluate-run skill
```
