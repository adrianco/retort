# Summary: Muse-Glimmer-1.5-30B · java/hermes-local/q4cpp · rep 1

- **Shape:** Java 21 + Spring Boot 3.5.5 REST API (Servlet/Tomcat, `JdbcTemplate`) with file-backed SQLite storage.
- **Structure:** 7 Java source files + 2 resource files across one package, 1 integration-test file (7 tests).
- **Interfaces:** 6 HTTP routes (5 `/books` CRUD + `/health`), 1 `books` SQLite table, 6 repository methods.
- **Notable:** Idiomatic layered design (controller / repository / records / `@RestControllerAdvice` error mapping), Bean Validation for required fields, real temp-file SQLite in tests on a random port — among the cleanest rest-api-crud implementations.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
