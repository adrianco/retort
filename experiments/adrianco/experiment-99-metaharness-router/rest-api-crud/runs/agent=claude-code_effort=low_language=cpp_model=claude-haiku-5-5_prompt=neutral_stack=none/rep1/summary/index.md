# Summary: cpp · claude-haiku-5-5 · rep 1

- **Shape:** C++17 REST API using cpp-httplib + nlohmann/json + SQLite, built with CMake FetchContent.
- **Structure:** 3 core modules (book, repository, app) + 1 entry point (main) + 1 test file.
- **Interfaces:** 6 HTTP routes (5 CRUD + /health), 1 `books` SQLite table.
- **Notable:** Clean layered design — HTTP (`app.cpp`) / domain+validation (`book.cpp`) / persistence (`repository.cpp`) — with a thread-safe, mutex-guarded repository and prepared statements throughout. Core logic is compiled into a `book_core` library shared by the service and the tests.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
