# Summary: rest-api-crud · hermes-local / Qwen3-Coder-Next-4bit · rep 1

- **Shape:** Flask REST API with Flask-SQLAlchemy over SQLite, application-factory pattern.
- **Structure:** 1 app module + 1 test module (23 tests in 5 classes), README, requirements.txt.
- **Interfaces:** 6 HTTP routes (health + 5 CRUD), 1 `books` table, `create_app()` factory with injectable DB.
- **Notable:** Clean idiomatic Flask; dependency-injectable `db` instance lets each test use an isolated temp-file SQLite DB. Extra validation beyond spec (year range, ISBN format). Missing-body cases return Flask's native `415` rather than the `400` the README lists.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
