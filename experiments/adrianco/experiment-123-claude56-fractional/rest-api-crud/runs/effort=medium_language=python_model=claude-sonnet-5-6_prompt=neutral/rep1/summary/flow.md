# Flow

```mermaid
sequenceDiagram
    Client->>app.py: POST /books {title, author, year, isbn}
    app.py->>app.py: _read_json() (Content-Length bounded)
    app.py->>app.py: validate_book() (title/author required)
    app.py->>BookStore: create(book)
    BookStore->>SQLite: INSERT INTO books (new connection)
    SQLite-->>BookStore: lastrowid
    BookStore-->>app.py: {id, ...book}
    app.py-->>Client: 201 {json}
```

A `POST /books` request is dispatched by `BookHandler._route`, which reads the
body with a Content-Length cap (`MAX_BODY_BYTES`), validates it via
`validate_book` (title and author required and trimmed; `year` must be a real
int in range; `isbn` optional), then calls `BookStore.create`, which opens a
fresh SQLite connection per operation (making the store thread-safe under
`ThreadingHTTPServer`) and returns the new row with its id. Errors are funneled
through `ApiError` into JSON responses with correct status codes; unhandled
exceptions become a 500. Notable: one connection per request (no pooling);
`PUT` is a whole-record replace rather than a partial patch; the author filter
is case-insensitive for ASCII only.
