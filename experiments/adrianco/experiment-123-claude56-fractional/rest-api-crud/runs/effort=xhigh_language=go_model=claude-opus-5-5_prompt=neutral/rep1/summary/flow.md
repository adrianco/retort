# Flow

```mermaid
sequenceDiagram
    Client->>handlers.go: POST /books {title,author,year,isbn}
    handlers.go->>handlers.go: decodeJSONBody + normalize + validate
    handlers.go->>store.go: Create(ctx, BookInput)
    store.go->>SQLite: INSERT ... RETURNING
    SQLite-->>store.go: row
    store.go-->>handlers.go: Book
    handlers.go-->>Client: 201 {json} + Location: /books/{id}
```

A `POST /books` request is routed by the Go 1.22+ method-aware `ServeMux`. The handler caps the body (1 MiB), decodes a single JSON object (rejecting trailing data and reporting typed decode errors as 400), trims whitespace, and validates that `title` and `author` are present (plus length/year/ISBN-format checks). It then inserts via a parameterized `INSERT ... RETURNING`, so the assigned id and timestamps come straight back, and responds `201` with a `Location` header. Requests pass through logging and panic-recovery middleware. DB access is serialized through a single connection (`SetMaxOpenConns(1)`), which also makes `:memory:` and concurrent writes safe.
