# Flow

```mermaid
sequenceDiagram
    Client->>handlers.rs: POST /books {json}
    handlers.rs->>handlers.rs: parse_json_body (to_bytes + serde_json)
    handlers.rs->>models.rs: BookInput::validate()
    models.rs-->>handlers.rs: ValidatedBookInput
    handlers.rs->>store.rs: create(&db, &validated)
    store.rs->>SQLite: INSERT INTO books ...
    SQLite-->>store.rs: last_insert_rowid
    store.rs-->>handlers.rs: Book
    handlers.rs-->>Client: 201 {book json}
```

A `POST /books` reads the raw body (capped at 1 MiB) and deserializes it with serde_json, mapping any read/parse failure to a JSON 400. `BookInput::validate` trims title and author and rejects missing or blank values with a 400. The validated input is inserted through a `Mutex`-guarded rusqlite connection and the stored book is returned with 201. The SQLite access is synchronous inside async handlers (no `spawn_blocking`); the body is parsed without checking `Content-Type`.
