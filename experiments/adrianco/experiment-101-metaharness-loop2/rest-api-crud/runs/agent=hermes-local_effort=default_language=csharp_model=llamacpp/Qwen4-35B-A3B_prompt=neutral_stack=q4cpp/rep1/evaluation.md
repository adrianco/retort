# Evaluation: csharp · llamacpp/Qwen4-35B-A3B · neutral · q4cpp · rep 1

## Summary

- **Factors:** language=csharp, model=llamacpp/Qwen4-35B-A3B, agent=hermes-local, prompt=neutral, stack=q4cpp, effort=default
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing
- **Tests:** 29 passed / 0 failed / 0 skipped (29 effective)
- **Build:** pass (from `defect_rate=1.0`, `scores.json`) — not re-run
- **Lint:** pass — `code_quality=1.0` (`scores.json`)
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 4 info)

Scores read from `scores.json` (not re-run): `test_coverage=0.9417`, `code_quality=1.0`, `defect_rate=1.0`, `maintainability=0.5278`, `idiomatic=0.88`, `token_efficiency=0.0150`. `defect_rate=1.0` confirms the build and test run both succeeded; `test_coverage=0.9417` is the coverage fraction (tests executed and passed — 29/29 per the agent log, 0 skips found by grep).

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `BookApi/Program.cs:60`; `BookApi/Data/BookRepository.cs:64` InsertAsync; test `BooksApiTests.cs:42` |
| R2 | GET /books lists all books | ✓ implemented | `BookApi/Program.cs:46`; `BookRepository.cs:83` GetAllAsync; test `BooksApiTests.cs:121` |
| R3 | GET /books supports ?author= filter | ✓ implemented | `BookRepository.cs:88-100` case-insensitive LIKE substring; test `BooksApiTests.cs:134` |
| R4 | GET /books/{id} returns single book (404 if absent) | ✓ implemented | `BookApi/Program.cs:52`; tests `BooksApiTests.cs:181,195,206` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `BookApi/Program.cs:72`; `BookRepository.cs:117` (existence-check avoids false 404); test `BooksApiTests.cs:215` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `BookApi/Program.cs:86`; `BookRepository.cs:145`; tests `BooksApiTests.cs:267,279` |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `BookRepository.cs` uses `Microsoft.Data.Sqlite` 11, real `Books` table (`:52`), file `books.db`; not in-memory |
| R8 | JSON responses with appropriate HTTP status codes | ✓ implemented | 201/200/404/400/204/503 across `Program.cs:33-92`; verified by status-code assertions throughout `BooksApiTests.cs` |
| R9 | Input validation: title and author required | ✓ implemented | `BookApi/Program.cs:106-113` `ValidateRequest`; tests `BooksApiTests.cs:75,87` (blank author too) |
| R10 | GET /health health-check | ✓ implemented | `BookApi/Program.cs:33`; test `BooksApiTests.cs:30` |
| R11 | README.md with setup/run instructions | ✓ implemented | `README.md` — layout, `dotnet build/run/test`, endpoint table, curl examples |
| R12 | At least 3 unit/integration tests | ✓ implemented | 29 `[Fact]` tests across `BooksApiTests.cs` (21) + `BookRepositoryTests.cs` (8); `test_coverage=0.9417 > 0` |

No prompt-factor requirements: `prompt=neutral` prescribes no methodology (`prompts/neutral.md`), so TASK.md / `REQUIREMENTS.json` is the whole spec.

## Build & Test

Not re-run — stored scores used per skill policy.

```text
scores.json: defect_rate=1.0  -> build + tests succeeded
scores.json: code_quality=1.0 -> lint/quality clean
scores.json: test_coverage=0.9417 -> tests executed (coverage fraction)
_agent_stdout.log: "dotnet build: 0 warnings, 0 errors; dotnet test: 29/29 passed (~0.3s)"
```

Skip scan (grep of `BookApi.Tests/*.cs` for `Skip=`, `[Fact(Skip`, `[Theory(Skip`): none found.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source, BookApi) | 344 (Program 123, BookRepository 210, Book 11) |
| Lines of code (tests) | 469 |
| Lines of code (total .cs) | 813 |
| Files (non-artifact) | 16 |
| Dependencies | BookApi: 1 (Microsoft.Data.Sqlite); Tests: 5 (xunit, Mvc.Testing, Test.Sdk, coverlet, xunit.runner) |
| Tests total | 29 |
| Tests effective | 29 |
| Skip ratio | 0% |
| Build duration | not re-run (~0.3s test run per agent log) |

## Findings

Top items by severity (full list in `findings.jsonl` — all info, no deductions):

1. [info] Health check genuinely probes the DB and returns 503 on failure (beyond R10)
2. [info] Non-numeric ids handled via `{id:int}` route constraint → 404 (tested)
3. [info] Extra year-range validation (1–2200) beyond the required title/author check
4. [info] `test_coverage=0.9417` is a coverage fraction, not a failure (`defect_rate=1.0`, 0 skips, 29/29 pass)

This is a clean pass: every requirement implemented and exercised by tests, build and tests green, no skipped/disabled tests, no spec gaps. `maintainability=0.5278` is the only mid-range stored metric; it is a quality score, not a defect, and is not treated as a finding.

## Reproduce

```bash
cd "experiments/adrianco/experiment-101-metaharness-loop2/rest-api-crud/runs/agent=hermes-local_effort=default_language=csharp_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                                   # stored build/test/quality scores (not re-run)
grep -rcE "\[Fact\]|\[Theory\]" BookApi.Tests/*.cs # test counts
grep -rnE "Skip\s*=|\(Skip" BookApi.Tests/*.cs     # skip scan (none)
# optional full re-run (slow; not required when scores.json present):
# dotnet test
```
