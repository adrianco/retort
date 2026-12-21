# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| main.m | HTTP/1.1 POSIX-socket server: request parsing, JSON response framing, `main()` bootstrap | `main()`, `handleConnection()`, `readExact()`, `reasonPhrase()` |
| BookAPI.h/.m | Socket-free request router + input validation; maps method/path to store ops and HTTP status | `BookAPI`, `-initWithStore:`, `-handleMethod:path:queryString:body:` |
| BookStore.h/.m | SQLite persistence layer with prepared statements and serialized access | `BookStore`, `-initWithPath:`, `-createBookWithTitle:author:year:isbn:`, `-bookWithID:`, `-allBooksWithAuthorFilter:`, `-updateBookWithID:...`, `-deleteBookWithID:` |
| Tests/BookAPITests.m | 20 handler/store unit assertions against a temp SQLite DB | `main()` (CHECK macro harness) |
| Tests/run_integration.sh | 10 end-to-end HTTP checks via curl against the real server | shell script |
| Makefile | Build/test/run targets; auto-detects Homebrew SQLite prefix | `all`, `test`, `run`, `clean` |
| README.md | Setup, run, API reference, test instructions | — |
