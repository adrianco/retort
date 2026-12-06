# Flow

```mermaid
sequenceDiagram
    Client->>app.ts: POST /books {title, author, year, isbn}
    app.ts->>routes/books.ts: router handler
    routes/books.ts->>routes/books.ts: validate title/author non-empty, year range
    routes/books.ts->>repository.ts: createBook(input)
    repository.ts->>db.ts: getDb()
    db.ts-->>repository.ts: Database (schema ensured)
    repository.ts->>repository.ts: INSERT then getBookById(lastInsertRowid)
    repository.ts-->>routes/books.ts: Book
    routes/books.ts-->>Client: 201 {json Book}
```

A `POST /books` request is parsed by `express.json()`, validated in `routes/books.ts` (title and author must be non-empty strings; year, if present, must parse to a number in 0–3000), then persisted via `repository.ts:createBook`, which uses a parameterized prepared statement against the SQLite connection from `db.ts`. The created row is re-read and returned as JSON with 201. Validation failures return 400; unexpected errors are caught and returned as 500. SQL access is synchronous (better-sqlite3) and parameterized, so no injection surface; author filtering uses a `LIKE %value%` substring match rather than exact equality.
