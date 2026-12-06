# Summary: agent=hermes-local language=python model=Qwen4-35B-A3B-4bit stack=q4 · rep 1

- **Shape:** Flask REST API over raw `sqlite3`, structured as an application factory + Blueprint (no ORM).
- **Structure:** 4 source modules + 1 entry point (`run.py`), 2 test files (27 integration tests).
- **Interfaces:** 6 HTTP routes (full CRUD + `?author=` filter + `/health`); 1 exported factory `create_app`.
- **Notable:** Clean separation (app/routes/db), centralized validation in `_clean_payload`, JSON error handlers for 404/405/500, author-indexed table, per-request connection on `g`. Validation goes beyond the spec (unknown-field rejection, `year`/`isbn` type checks).

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
