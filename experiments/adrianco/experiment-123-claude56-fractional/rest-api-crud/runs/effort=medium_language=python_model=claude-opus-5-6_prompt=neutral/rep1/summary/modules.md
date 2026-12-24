# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| app.py | Flask app factory, SQLite access, route handlers, validation | `create_app()`, `connect()`, `parse_book()`, `ValidationError` |
| test_app.py | pytest integration tests against a temp-file SQLite DB | 13 test functions (several parametrized) |
| README.md | Setup, run, test, endpoint and field documentation | — |
| requirements.txt / requirements-dev.txt | Runtime (`flask`) and dev (`pytest`) dependencies | — |
