# Flow

```mermaid
sequenceDiagram
    Client->>lib.rs: POST /books {title, author, year, isbn}
    lib.rs->>lib.rs: validate(&input)
    lib.rs->>SQLite: INSERT INTO books (...)
    SQLite-->>lib.rs: last_insert_rowid()
    lib.rs-->>Client: 201 {Book json}
```

A `POST /books` request is deserialized into `CreateBook`, then `validate()` enforces non-blank `title`/`author` and a `year` in 0..=2100, returning `400 {"error"}` on failure. On success the handler locks the shared `Mutex<Connection>`, inserts the row, reads back `last_insert_rowid()`, and returns `201` with the full `Book` as JSON. Persistence is real on-disk SQLite (via `rusqlite` bundled), so rows survive process restarts. DB access is synchronous inside async handlers, guarded by a single process-wide mutex — fine for the task's scale but a serialization point under concurrency.
