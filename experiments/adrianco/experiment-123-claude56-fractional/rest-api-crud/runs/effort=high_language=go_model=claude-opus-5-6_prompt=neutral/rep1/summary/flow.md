# Flow

```mermaid
sequenceDiagram
    Client->>api.go: POST /books {json}
    api.go->>api.go: readBook() decode + validate (title/author required)
    api.go->>store.go: Create(ctx, Book)
    store.go->>SQLite: INSERT INTO books ...
    SQLite-->>store.go: LastInsertId
    store.go-->>api.go: Book{ID}
    api.go-->>Client: 201 + Location + {json}
```

A `POST /books` request is size-limited (`MaxBytesReader`, 1 MiB) and decoded by `readBook`, which rejects trailing data, unknown-typed fields, and missing/blank `title` or `author` with a structured 400 (`{"error":"validation failed","fields":{...}}`). On success `Store.Create` inserts a row via a parameterized query and returns the book with its auto-incremented `ID`; the handler sets a `Location` header and returns 201. Validation runs before any DB access, SQL is fully parameterized (a `' OR 1=1 --` author filter is tested and returns no rows), and store errors are mapped: `ErrNotFound` → 404, anything else logged and returned as an opaque 500 so internals are never leaked.
