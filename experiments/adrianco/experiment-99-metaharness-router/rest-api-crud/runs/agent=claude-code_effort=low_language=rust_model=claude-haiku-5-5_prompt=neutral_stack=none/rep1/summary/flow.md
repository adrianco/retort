# Flow

```mermaid
sequenceDiagram
    Client->>lib.rs: POST /books {json}
    lib.rs->>model.rs: BookPayload::validate()
    model.rs-->>lib.rs: NewBook (or ValidationErrors → 422)
    lib.rs->>db.rs: Store::insert(&NewBook)
    db.rs->>SQLite: INSERT INTO books ...
    SQLite-->>db.rs: last_insert_rowid()
    db.rs-->>lib.rs: Book
    lib.rs-->>Client: 201 {json Book}
```

A `POST /books` request reads the raw body as bytes, parses it into a `BookPayload` (a parse failure maps to `400 Bad Request`), then validates it: `title` and `author` are required, `year` must fall in 1–9999, and `isbn` — if present — must pass an ISBN-10/13 checksum, otherwise `422 Unprocessable Entity` with a `details` list. A valid `NewBook` is inserted through a `Mutex`-guarded `rusqlite::Connection`, and the persisted `Book` (with its new id) is returned as `201`. Notable: validation rejections use `422` rather than `400`; DB access is synchronous behind a `Mutex` inside async handlers; errors are centralised through the `ApiError` enum's `IntoResponse` impl.
