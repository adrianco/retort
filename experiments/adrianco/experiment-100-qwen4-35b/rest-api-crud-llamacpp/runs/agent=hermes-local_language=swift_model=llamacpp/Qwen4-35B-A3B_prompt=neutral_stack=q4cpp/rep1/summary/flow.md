# Flow

```mermaid
sequenceDiagram
    Client->>BookRoutes: POST /books {title, author, ...}
    BookRoutes->>BookRoutes: decodeJSONBody + validatedField
    BookRoutes->>BookStore: create(title, author, year, isbn)
    BookStore->>SQLite: INSERT (write transaction)
    SQLite-->>BookStore: lastInsertedRowID
    BookStore-->>BookRoutes: Book(id, ...)
    BookRoutes-->>Client: 201 + Location, {json}
```

A `POST /books` request has its body decoded with a plain `JSONDecoder` (independent of the `Content-Type` header), then `title`/`author` are validated as non-empty after trimming. The validated fields are written in a single GRDB write transaction, and the generated id is read from `db.lastInsertedRowID` within that same transaction (GRDB 7 made `insert` non-mutating). The persisted `Book` is encoded as JSON with a `201 Created` status and a `Location: /books/{id}` header. Errors flow through `errorResponse(from:)`, which maps `APIError` to its status, `DecodingError` to 400, and anything else to 500, always emitting an `{"error": "..."}` envelope. Notable: validation trims whitespace and rejects empty strings; the `?author=` filter uses `instr(LOWER(...))` so user input cannot act as a LIKE wildcard; concurrency is serialised through a single `DatabaseQueue` connection.
