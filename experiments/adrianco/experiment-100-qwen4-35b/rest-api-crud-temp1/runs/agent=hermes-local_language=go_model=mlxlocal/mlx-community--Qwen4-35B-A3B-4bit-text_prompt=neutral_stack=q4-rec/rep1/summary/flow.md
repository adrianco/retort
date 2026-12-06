# Flow

```mermaid
sequenceDiagram
    Client->>api.go: POST /books {title,author,...}
    api.go->>api.go: decodeBody + validate()
    api.go->>store.go: Create(Book)
    store.go->>SQLite: INSERT ... RETURNING id
    SQLite-->>store.go: lastInsertId
    store.go-->>api.go: Book{ID,...}
    api.go-->>Client: 201 {json} + Location
```

A `POST /books` request is size-limited (1 MiB), decoded into `bookRequest`, then validated (title and author required, else `400`). On success `store.Create` inserts the row through the single-connection SQLite pool and returns the generated ID, which `handleCreate` echoes back as `201` JSON with a `Location: /books/{id}` header. Errors from the store surface as `500`. No pagination; author filtering is a case-insensitive exact match done in SQL.
