# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| Sources/BookAPIKit/Book.swift | API model (`Book`) and request payload (`BookPayload`) | `Book`, `BookPayload` |
| Sources/BookAPIKit/BookStore.swift | SQLite-backed persistence via GRDB `DatabaseQueue` | `BookStore`, `BookRecord` |
| Sources/BookAPIKit/BookRoutes.swift | Route registration, error mapping, request helpers | `configure(_:databasePath:)`, `APIError` |
| Sources/BookAPI/entrypoint.swift | Executable entry point; reads `PORT` / `BOOKS_DB_PATH` | `Entrypoint.main()` |
| Tests/BookAPIKitTests/BookStoreTests.swift | Unit tests for the persistence layer | 8 `@Test` functions |
| Tests/BookAPIKitTests/RoutesTests.swift | In-process HTTP integration tests via VaporTesting | 9 `@Test` functions |
