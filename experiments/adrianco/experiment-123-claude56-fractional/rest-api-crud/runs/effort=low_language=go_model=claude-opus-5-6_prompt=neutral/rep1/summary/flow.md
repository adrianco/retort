# Flow

```mermaid
sequenceDiagram
    Client->>handlers.go: POST /books {json}
    handlers.go->>handlers.go: readBook() decode + validate
    handlers.go->>store.go: Create(ctx, book)
    store.go->>SQLite: INSERT INTO books
    SQLite-->>store.go: LastInsertId
    store.go-->>handlers.go: Book{ID,...}
    handlers.go-->>Client: 201 {json} + Location
```

A `POST /books` request is routed by the `net/http` ServeMux to `createBook`,
which calls `readBook` to decode exactly one JSON object (with a 1 MiB body cap),
trim whitespace, and run `validate` (title/author required, year 0–9999). On
success it inserts via `Store.Create` and returns 201 with the created book and a
`Location` header. Validation failures return 400 with a per-field `fields` map;
store `ErrNotFound` maps to 404; other store errors are logged and return 500.
Notable: standard-library routing only (no framework), SQLite via pure-Go
`modernc.org/sqlite`, single DB connection so `:memory:` works, and defensive
decoding (rejects trailing data, wrong types, oversized bodies).
