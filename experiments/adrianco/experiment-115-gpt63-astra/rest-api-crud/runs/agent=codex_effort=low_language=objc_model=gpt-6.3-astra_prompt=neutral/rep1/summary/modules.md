# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| main.m | Objective-C HTTP server: socket accept loop, HTTP parse, routing, validation, SQLite access, JSON replies | `main()`, `serve()`, `route()`, `reply()`, `validBook()` |
| test_books.py | Python `unittest` integration tests driving the compiled `books` binary over a socketpair in `--socket-stdin` mode | `Books` TestCase (`test_lifecycle`, `test_filter_and_restart`, `test_invalid`, `test_missing`) |
| Makefile | Build (`clang -fobjc-arc` → `books`) and `test` target | `books`, `test` |
| README.md | Setup/run instructions, route table, request format notes | — |
