# Summary: cpp · Muse-Glimmer-1.5-30B · neutral · q4cpp · rep 1

- **Shape:** C++17 REST API using Boost.Beast/Asio HTTP server with a SQLite-backed store and a self-contained JSON codec.
- **Structure:** 6 source files (3 .cpp, 3 .hpp incl. a header-only JSON lib) + 1 test file.
- **Interfaces:** 6 HTTP routes (full CRUD + `?author=` filter + `/health`); `BookStore` and `HttpServer` library APIs; 3-flag CLI.
- **Notable:** Writes its own JSON parser/serializer rather than pulling nlohmann/httplib (none available on the machine); thread-safe store with prepared statements and WAL; integration tests drive a live server over raw POSIX sockets. Agent reported fixing a use-after-free found via ASan/UBSan.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
