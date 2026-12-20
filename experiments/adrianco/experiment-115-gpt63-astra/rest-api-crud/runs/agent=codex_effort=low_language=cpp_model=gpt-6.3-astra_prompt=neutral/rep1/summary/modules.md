# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| api.hpp | Header-only core: SQLite `Statement` RAII wrapper, request router, DB open/migrate | `Statement`, `route()`, `database()`, `error()`, `decode()` |
| main.cpp | Boost.Beast HTTP server: accept loop, per-connection handler, thread pool | `main()`, `serve()` |
| tests.cpp | CTest in-memory handler tests (invoked with a sub-test name argument) | `main()` (dispatches `health`/`validation`/`collection`/`changes`) |
| tests.py | Python HTTP integration tests driving the real server binary | `API` (unittest TestCase, 4 tests) |
| CMakeLists.txt | Build config: `books` + `api_tests` targets, Boost.json/SQLite3/Threads, 4 CTest cases | — |
| README.md | Setup and run instructions | — |
