# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| app.py | Flask HTTP server, route handlers, SQLAlchemy `Book` model, validation | `create_app()`, `db` |
| test_app.py | pytest integration tests (fixtures + 23 tests) | `db`, `app`, `client` fixtures; 5 test classes |
| requirements.txt | Python dependencies | flask, flask-sqlalchemy, pytest |
| README.md | Setup, run, and API usage documentation | — |
