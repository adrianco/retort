# Summary: effort=low_language=python_model=claude-sonnet-5-5_prompt=neutral · rep 1

- **Shape:** Flask REST API with a raw-`sqlite3` embedded store, built via an app factory.
- **Structure:** 1 source module, 1 test file (5 tests).
- **Interfaces:** 6 HTTP routes (health + full books CRUD with `?author=` filter); 1 exported factory `create_app()`.
- **Notable:** Very compact (101-line `app.py`); no ORM, parameterized SQL throughout; validation covers title/author/year/isbn types. DELETE is not idempotent (second delete → 404). No pagination.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
