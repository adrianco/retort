# Summary: agent=hermes-local model=Qwen3-Coder-Next-4bit prompt=neutral stack=m80 · rep 1

- **Shape:** Flask REST API with raw `sqlite3` persistence (no ORM), single-file app.
- **Structure:** 1 source module (`app.py`), 1 test file (`test_app.py`, 11 tests), README + requirements.
- **Interfaces:** 6 HTTP routes (health + full CRUD on `/books`, with `?author=` filter); 0 CLI commands; 0 exported library functions.
- **Notable:** Idiomatic per-request connection on Flask `g` with `teardown_appcontext`; parameterised SQL throughout; dynamic partial-update query in PUT. Uses deprecated `datetime.utcnow()` and runs with `debug=True` on `0.0.0.0`.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
