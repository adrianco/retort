# Summary: java · hermes-local · tcap · rep 1

- **Shape:** Spring Boot 3.5 REST API (Java 17) with layered controller/service/repository and SQLite via JdbcTemplate.
- **Structure:** 13 main source files (11 Java + schema.sql + application.properties), 2 test files.
- **Interfaces:** 6 HTTP routes (5 CRUD on `/books` + `/health`); one `books` table.
- **Notable:** Clean layered architecture with an interface-based repository, centralized `@RestControllerAdvice` error handling, and 25 tests (16 MockMvc integration + 9 mocked-service unit). Goes beyond spec with case-insensitive author filtering and explicit handling of malformed JSON / non-numeric path IDs.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
