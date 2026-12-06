# Summary: swift · hermes-local · llamacpp/Qwen4-35B-A3B · q4cpp · rep 1

- **Shape:** Swift Vapor 4 REST API with GRDB/SQLite persistence, split into a `BookAPIKit` library + thin executable.
- **Structure:** 4 source modules, 2 test files (17 tests total).
- **Interfaces:** 6 HTTP routes (health + full CRUD), 5 exported `BookStore` methods, 1 SQLite table.
- **Notable:** Clean library/executable split enables in-process `VaporTesting`; content-type-agnostic body decoding; partial `PUT`; substring author filter via `instr` (wildcard-safe); env-configured port/db path.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
