# Flow

```mermaid
sequenceDiagram
    Client->>main.rs: POST /books {title,author,year,isbn}
    main.rs->>main.rs: validate(BodyInput) (trim, require title+author)
    main.rs->>Db: run(spawn_blocking closure)
    Db->>SQLite: INSERT ... RETURNING id
    SQLite-->>Db: id
    Db-->>main.rs: Book{id, fields}
    main.rs-->>Client: 201 {json Book}
```

A `POST /books` request is first validated by `validate()`, which maps a `JsonRejection` to its own status (400 for malformed JSON) and returns 422 if the trimmed `title` or `author` is empty. On success the handler calls `Db::run`, which acquires the `Mutex<Connection>` inside `tokio::task::spawn_blocking` — keeping the synchronous rusqlite call off the async executor — and runs an `INSERT ... RETURNING id`. The new `Book` is serialized (with `#[serde(flatten)]` merging `id` and the fields) and returned with HTTP 201. Reads/updates/deletes follow the same `spawn_blocking` path; a zero row-count on update/delete, or a `None` on fetch, maps to 404. Note: a single shared connection serialized by a `Mutex` means DB access is effectively single-threaded under load.
