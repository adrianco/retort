# Summary: rest-api-crud · java / hermes-local / tcap · rep 1

- **Shape:** Spring Boot 3.5 REST API with SQLite persistence via `JdbcTemplate` (no ORM).
- **Structure:** 5 main Java files + 2 resources, 3 test files (26 tests total).
- **Interfaces:** 6 HTTP routes (5 CRUD + `/health`), 1 `books` table, 6 repository methods.
- **Notable:** Clean idiomatic Spring Boot — records for the model/DTO, manual
  (annotation-free) validation, a `@RestControllerAdvice` for JSON errors, and
  integration tests that run against a real throwaway SQLite file rather than mocks.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
