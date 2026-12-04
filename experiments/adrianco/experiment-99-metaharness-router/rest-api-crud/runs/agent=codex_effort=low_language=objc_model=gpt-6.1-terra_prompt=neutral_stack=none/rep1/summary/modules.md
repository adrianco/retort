# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| main.m | HTTP server: socket accept loop, request parsing, routing, SQLite persistence | `main()`, `route()`, `handleClient()`, `respond()`, `validBook()`, `fetchBook()` |
| tests.m | Integration tests; `#include`s main.m with `main` renamed to `server_main`, drives `handleClient` over a socketpair | `main()`, `request()`, `testHealth()`, `testCRUD()`, `testFilterAndValidation()` |
| Makefile | Build + test targets | `books`, `tests`, `test`, `clean` |
| README.md | Setup/run docs, endpoint list, data model | — |
