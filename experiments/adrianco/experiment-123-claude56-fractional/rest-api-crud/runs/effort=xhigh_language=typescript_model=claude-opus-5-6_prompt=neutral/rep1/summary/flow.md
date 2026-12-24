# Flow

```mermaid
sequenceDiagram
    Client->>app.ts: POST /books {title, author, year, isbn}
    app.ts->>app.ts: bookBody(req) — check Content-Type, validateBook()
    app.ts->>validation.ts: validateBook(body)
    validation.ts-->>app.ts: {ok:true, value} | {ok:false, errors}
    app.ts->>repository.ts: books.create(input)
    repository.ts->>SQLite: INSERT ... RETURNING
    SQLite-->>repository.ts: row
    repository.ts-->>app.ts: Book
    app.ts-->>Client: 201 + Location /books/{id} + JSON
```

A `POST /books` request is first checked for an `application/json` Content-Type (415 otherwise), then validated by `validation.ts:validateBook` which collects all field errors at once (400 with a `details` array on failure). On success the handler calls `repository.ts:BookRepository.create`, which runs a parameterized `INSERT ... RETURNING` against the `node:sqlite` database and returns the persisted row. The handler responds 201 with a `Location` header and the created book as JSON. Errors raised anywhere flow to a single JSON error handler that maps 4xx `HttpError`s to their status and masks anything else as 500 without leaking internals. Notable: parameterized statements (SQL-injection safe, tested), Unicode-aware case-insensitive author filtering via a custom `fold()` SQL function, full-replace PUT semantics, and graceful SIGINT/SIGTERM shutdown.
