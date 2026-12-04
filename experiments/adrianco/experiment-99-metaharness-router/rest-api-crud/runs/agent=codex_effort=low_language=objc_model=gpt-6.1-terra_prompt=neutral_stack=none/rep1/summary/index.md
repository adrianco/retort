# Summary: agent=codex effort=low language=objc model=gpt-6.1-terra prompt=neutral stack=none · rep 1

- **Shape:** Objective-C REST service built on Foundation + a hand-rolled BSD-socket HTTP/1.1 server, with SQLite persistence.
- **Structure:** 1 source module (`main.m`), 1 test module (`tests.m` which `#include`s `main.m`), Makefile + README.
- **Interfaces:** 6 HTTP routes (health + full books CRUD with `?author=` filter); SQLite `books` table.
- **Notable:** Unusually hardened for a "low effort" run — request-size cap, `Transfer-Encoding` rejection, strict `Content-Length` parsing, SQLPrepared-statement binds, year-range + boolean-type validation. Tests drive the real `handleClient` over a `socketpair`, so they exercise genuine HTTP parsing rather than calling handlers directly.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
