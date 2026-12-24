# Flow

```mermaid
sequenceDiagram
    Client->>handlers.rs: POST /books {title,author,...}
    handlers.rs->>model.rs: BookInput::validate()
    model.rs-->>handlers.rs: NewBook (or 400)
    handlers.rs->>db.rs: spawn_blocking(db.create(&new))
    db.rs->>SQLite: INSERT ... RETURNING
    SQLite-->>db.rs: row
    db.rs-->>handlers.rs: Book
    handlers.rs-->>Client: 201 Book + Location header
```

A `POST /books` first deserializes the body into `BookInput`; `validate()` trims
fields and requires non-blank `title` and `author`, returning `400` otherwise. The
validated `NewBook` is handed to `Db::create`, which runs on a blocking thread pool
(`tokio::task::spawn_blocking`) because rusqlite is synchronous. The insert uses a
parameterized `RETURNING` statement, and the row is serialized back as JSON with
`201 Created` and a `Location: /books/{id}` header. DB access is serialized through
an `Arc<Mutex<Connection>>`; the poisoned-lock path recovers via
`PoisonError::into_inner`. No connection pooling (single connection), and the list
filter is an exact case-insensitive author match rather than a substring search.
