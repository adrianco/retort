# Flow

```mermaid
sequenceDiagram
    Client->>handlers.go: POST /books {json}
    handlers.go->>handlers.go: decodeAndValidate (DisallowUnknownFields, validate)
    handlers.go->>store.go: Store.Create(&Book)
    store.go->>SQLite: INSERT INTO books ...
    SQLite-->>store.go: LastInsertId
    store.go-->>handlers.go: nil (b.ID set)
    handlers.go-->>Client: 201 {Book} + Location: /books/{id}
```

A `POST /books` request is decoded by `decodeAndValidate`, which caps the body at 1 MiB, rejects unknown fields and trailing content, and runs `bookInput.validate()` (title/author required, year range, optional ISBN format). On success the handler calls `Store.Create`, which inserts the row via `modernc.org/sqlite` (pure-Go driver, `SetMaxOpenConns(1)` for single-writer safety) and back-fills the generated ID, then returns 201 with the JSON book and a `Location` header. Errors are mapped to appropriate codes (400 validation/decode, 404 via `ErrNotFound`, 500 otherwise). No auth and no pagination — both outside the task spec.
