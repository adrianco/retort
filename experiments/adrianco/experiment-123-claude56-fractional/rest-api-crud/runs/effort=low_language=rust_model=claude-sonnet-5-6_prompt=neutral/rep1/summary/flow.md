# Flow

```mermaid
sequenceDiagram
    Client->>lib.rs: POST /books {title, author, year, isbn}
    lib.rs->>models.rs: BookInput::validate()
    models.rs-->>lib.rs: NewBook (or 400 ApiError)
    lib.rs->>lib.rs: with_db (spawn_blocking + Mutex lock)
    lib.rs->>db.rs: insert(conn, new)
    db.rs-->>lib.rs: Book (INSERT ... RETURNING *)
    lib.rs-->>Client: 201 {Book} + Location header
```

A `POST /books` request is deserialized into `BookInput`; `validate()` trims `title`/`author` and rejects blank/missing values with a 400 `{"error": ...}`. The validated `NewBook` is handed to `with_db`, which runs the blocking SQLite work on `spawn_blocking` and takes a `Mutex` lock over the single shared `Connection` (poison-tolerant via `into_inner`). `db::insert` performs an `INSERT ... RETURNING *` and the handler responds 201 with the created `Book` as JSON plus a `Location` header. DB access is correctly moved off the async worker threads; a single shared connection serialized by a mutex is the one concurrency bottleneck.
