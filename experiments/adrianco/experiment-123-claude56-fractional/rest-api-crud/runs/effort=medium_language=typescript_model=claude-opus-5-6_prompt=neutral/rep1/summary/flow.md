# Flow

```mermaid
sequenceDiagram
    Client->>app.ts: POST /books {title,author,year,isbn}
    app.ts->>validation.ts: validateBook(body)
    validation.ts-->>app.ts: {ok:true, value}
    app.ts->>store.ts: create(value)
    store.ts->>SQLite: INSERT ... RETURNING
    SQLite-->>store.ts: row
    store.ts-->>app.ts: Book
    app.ts-->>Client: 201 + Location, JSON Book
```

A `POST /books` request is JSON-parsed by `express.json()`, validated by `validateBook` (title/author
required non-empty strings; year integer, isbn string, both optional), then inserted via a prepared
`INSERT ... RETURNING` statement and returned as `201` with a `Location` header. Validation failures
throw an `HttpError(400)` carrying a `details` array; a central `ErrorRequestHandler` maps 4xx errors
(including body-parser's malformed-JSON error) to JSON and unexpected errors to `500`. Parameterized
queries are used throughout (a SQL-injection test confirms the author filter is treated as data).
