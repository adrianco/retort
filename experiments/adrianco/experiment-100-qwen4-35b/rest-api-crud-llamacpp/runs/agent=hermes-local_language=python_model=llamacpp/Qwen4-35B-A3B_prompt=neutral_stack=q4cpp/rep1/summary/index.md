# Summary: Qwen4-35B-A3B_prompt=neutral_stack=q4cpp · rep 1

- **Shape:** Flask REST API with an application factory over embedded SQLite (`sqlite3`), no ORM.
- **Structure:** 1 source module (`app.py`), 1 test module (`test_app.py`, 20 tests).
- **Interfaces:** 6 HTTP routes (health + full books CRUD) backed by a single `books` table.
- **Notable:** Clean `create_app()` factory with per-request connection on Flask `g`, JSON error handlers for 400/404/405, a dedicated `validate_book_payload()` with a `ValidationError` type, and case-insensitive `?author=` filtering.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
