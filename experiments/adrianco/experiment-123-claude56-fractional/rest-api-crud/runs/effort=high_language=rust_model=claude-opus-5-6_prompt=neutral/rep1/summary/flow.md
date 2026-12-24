# Flow

```mermaid
sequenceDiagram
    Client->>api.rs: POST /books {title, author, year, isbn}
    api.rs->>model.rs: BookInput::validate()
    model.rs-->>api.rs: NewBook (or 400 FieldErrors)
    api.rs->>api.rs: spawn_blocking
    api.rs->>store.rs: create(&NewBook)
    store.rs->>SQLite: INSERT ... RETURNING
    SQLite-->>store.rs: row
    store.rs-->>api.rs: Book
    api.rs-->>Client: 201 {json} + Location /books/{id}
```

A `POST /books` deserializes the body into `BookInput` (all fields optional, so a missing
`title`/`author` becomes a validation error rather than a deserialization failure).
`validate()` trims text, treats blank strings as absent, range-checks `year`, and collects every
failing field at once (returning `400` with a `fields` map). The validated `NewBook` is persisted
on a blocking thread (`spawn_blocking`) so the SQLite call never stalls the async executor; the
insert uses `RETURNING` to echo the stored row, which is returned as `201` JSON with a `Location`
header. Notable: author filtering is case-insensitive via `COLLATE NOCASE`, SQL injection is
prevented by parameter binding, and the DB lock recovers from poisoning rather than propagating a
panic.
