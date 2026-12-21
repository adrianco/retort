# Summary: cpp · Muse-Glimmer-1.5-30B-medium · q4med · rep 1

- **Shape:** C++17 REST API — cpp-httplib + nlohmann/json HTTP layer over a SQLite-backed store, built with CMake.
- **Structure:** 4 source modules (main, server, store, header) + 1 test file (5 doctest cases); httplib/json/sqlite/doctest vendored under `third_party/`.
- **Interfaces:** 6 HTTP routes (health + full books CRUD with `?author=` filter), plus a 6-method `Store` class API and a 1-table `books` schema.
- **Notable:** Clean separation of HTTP parsing/validation (server.cpp) from persistence (store.cpp); mutex-serialized single SQLite connection; partial-update semantics with explicit null-to-clear; method-not-allowed (405) routing. One `books` table.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
