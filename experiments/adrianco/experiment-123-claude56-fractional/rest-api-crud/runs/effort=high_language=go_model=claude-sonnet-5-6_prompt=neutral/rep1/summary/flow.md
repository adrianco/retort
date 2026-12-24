# Flow

```mermaid
sequenceDiagram
    Client->>handlers.go: POST /books {json}
    handlers.go->>handlers.go: readBook() decode + validate
    handlers.go->>store.go: Create(ctx, Book)
    store.go->>SQLite: INSERT INTO books
    SQLite-->>store.go: LastInsertId
    store.go-->>handlers.go: Book{ID}
    handlers.go-->>Client: 201 + Location + {json}
```

A `POST /books` request is decoded with a 1 MiB cap and a strict single-JSON-value check (`readBook`), trimmed, and validated (title and author required, year non-negative). On success the handler calls `Store.Create`, which inserts the row and returns the server-assigned ID; the response is `201 Created` with a `Location` header and the JSON book. Notable: no pagination on list (full table scan, acceptable for the task); `?author=` filter is ASCII-case-insensitive exact match; graceful shutdown and 405/Allow handling go beyond the spec.
