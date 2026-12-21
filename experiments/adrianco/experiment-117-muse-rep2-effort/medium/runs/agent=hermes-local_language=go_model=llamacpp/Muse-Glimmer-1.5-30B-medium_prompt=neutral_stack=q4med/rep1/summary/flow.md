# Flow

```mermaid
sequenceDiagram
    Client->>handlers.go: POST /books {json}
    handlers.go->>handlers.go: decodeBook() validate title/author
    handlers.go->>store.go: Store.Create(Book)
    store.go->>SQLite: INSERT INTO books ...
    SQLite-->>store.go: LastInsertId
    store.go-->>handlers.go: Book{ID:...}
    handlers.go-->>Client: 201 {json}
```

A `POST /books` request is decoded by `decodeBook`, which trims and rejects a blank
`title` or `author` (400), rejects unknown JSON fields (`DisallowUnknownFields`), and
rejects a negative `year`. On success `Store.Create` inserts a row and returns the book
with its generated `id`, serialized as JSON with status 201. Reads/updates/deletes map
`ErrNotFound` to 404 and other store errors to 500; invalid path ids return 400. A single
SQLite connection (`SetMaxOpenConns(1)`) serializes access to avoid lock contention.
