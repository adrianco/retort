# Evaluation: agent=hermes-local language=csharp model=llamacpp/Muse-Glimmer-1.5-30B-medium prompt=neutral stack=q4med · rep 1

## Summary

- **Factors:** language=csharp, agent=hermes-local, model=llamacpp/Muse-Glimmer-1.5-30B-medium, prompt=neutral, stack=q4med
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list from `REQUIREMENTS.json`)
- **Tests:** 10 passed / 0 failed / 0 skipped (10 effective) — 6 `[Fact]` + 1 `[Theory]`×4 `[InlineData]`
- **Build:** pass — `test_coverage=0.9617`, `defect_rate=1.0` from `scores.json` (build + tests ran)
- **Lint:** pass — `code_quality=1.0` from `scores.json`
- **Architecture:** `run-summary` skill unavailable in this session — see Architecture note below
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 4 info — all enhancements)

The neutral prompt factor (`prompts/neutral.md`) prescribes no methodology and adds only
"include tests," already covered by R12, so there are no additional `P*` requirements.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `BookApi/Program.cs:22-28`; `BookRepository.CreateAsync` `Data/BookRepository.cs:60-71` |
| R2 | GET /books lists all books | ✓ implemented | `Program.cs:30-31`; `BookRepository.ListAsync:73-95` |
| R3 | GET /books supports ?author= filter | ✓ implemented | `Program.cs:30` binds `author`; filter SQL `Data/BookRepository.cs:83-88` (case-insensitive substring); test `BookApiTests.cs:81-90` |
| R4 | GET /books/{id} returns one book (404 if absent) | ✓ implemented | `Program.cs:33-37`; test `BookApiTests.cs:92-101` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `Program.cs:39-45`; `BookRepository.UpdateAsync:107-116`; test `BookApiTests.cs:103-119` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `Program.cs:47-49`; `BookRepository.DeleteAsync:118-125`; test `BookApiTests.cs:121-128` |
| R7 | Data stored in SQLite | ✓ implemented | `Microsoft.Data.Sqlite` `BookApi.csproj`; `Data/BookRepository.cs:17-39` (ReadWriteCreate, CREATE TABLE books) |
| R8 | JSON responses + appropriate status codes | ✓ implemented | `Results.Created`/`Ok`/`NotFound`/`BadRequest`/`NoContent`/`Json(503)` throughout `Program.cs:15-49` |
| R9 | Validation: title and author required | ✓ implemented | `Validate()` `Program.cs:53-60`; test `BookApiTests.cs:69-78` (null/blank → 400) |
| R10 | GET /health health-check endpoint | ✓ implemented | `Program.cs:15-20` (probes DB via `PingAsync`); test `BookApiTests.cs:48-55` |
| R11 | README.md with setup and run instructions | ✓ implemented | `README.md` — prerequisites, restore, run, test, endpoint table, curl examples |
| R12 | At least 3 unit/integration tests | ✓ implemented | `BookApiTests.cs` — 10 effective test cases; `test_coverage=0.9617` (> 0) |

## Build & Test

Build/test/lint were **not re-run** — scores read from `scores.json` (inline gate output):

```text
scores.json:
{"code_quality": 1.0, "token_efficiency": 0.00785, "test_coverage": 0.9617,
 "defect_rate": 1.0, "maintainability": 0.5706, "idiomatic": 0.86}
```

- `test_coverage=0.9617` ⇒ build succeeded and tests executed and passed.
- `defect_rate=1.0` ⇒ build + test succeeded.
- `code_quality=1.0` ⇒ lint/quality clean.

Skip scan (`Skip=` / `[Ignore]` across `BookApi.Tests/*.cs`): 0 matches — no skipped or disabled tests.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only, *.cs) | 338 |
| Files (source, excl. bin/obj) | 9 |
| Dependencies (PackageReference) | 6 (1 app: Microsoft.Data.Sqlite; 5 test) |
| Tests total | 10 (6 Fact + 4 Theory cases) |
| Tests effective | 10 |
| Skip ratio | 0% |
| Build | pass (test_coverage=0.9617) |

## Architecture

`run-summary` skill unavailable in this session — summary not generated. Structure is small and
flat: `Program.cs` (minimal-API routes + `Validate`), `Models/Book.cs` (`Book`/`BookInput`
records), `Data/BookRepository.cs` (parameterised SQLite data access, connection-per-operation),
`BookApi.Tests/BookApiTests.cs` (in-process `WebApplicationFactory<Program>` integration tests
with an isolated temp SQLite DB per test run).

## Findings

All findings are info-level enhancements (full list in `findings.jsonl`); no defects, no missing
requirements, no skipped tests:

1. [info] Year range validation (0–2100) beyond spec — `Program.cs:58-59`
2. [info] PUT validates body and returns 400 like POST — `Program.cs:41-42`
3. [info] Author filter is case-insensitive substring match — `Data/BookRepository.cs:85-86`
4. [info] /health actually probes the DB (SELECT 1, 503 on failure) — `Program.cs:15-20`

## Reproduce

```bash
cd "experiments/adrianco/experiment-117-muse-rep2-effort/medium/runs/agent=hermes-local_language=csharp_model=llamacpp/Muse-Glimmer-1.5-30B-medium_prompt=neutral_stack=q4med/rep1"
cat scores.json                                              # stored build/test/lint scores
cat ../../../../REQUIREMENTS.json                            # pinned 12-requirement checklist
grep -rnE "Skip\s*=|\[Ignore\]" BookApi.Tests --include="*.cs" | wc -l   # skip scan -> 0
grep -roE "\[Fact\]|\[Theory\]|\[InlineData" BookApi.Tests --include="*.cs" | wc -l
find BookApi BookApi.Tests -name '*.cs' -not -path '*/bin/*' -not -path '*/obj/*' | xargs wc -l | tail -1
```
