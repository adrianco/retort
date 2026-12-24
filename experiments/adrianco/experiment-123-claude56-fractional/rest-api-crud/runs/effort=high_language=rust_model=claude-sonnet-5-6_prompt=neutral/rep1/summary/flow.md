# Flow

```mermaid
sequenceDiagram
    Client->>lib.rs: POST /books {title, author, year, isbn}
    lib.rs->>model.rs: BookInput::validate()
    model.rs-->>lib.rs: NewBook (or 400 "title/author is required")
    lib.rs->>db.rs: db.create(NewBook)
    db.rs->>db.rs: spawn_blocking: INSERT ... RETURNING
    db.rs-->>lib.rs: Book
    lib.rs-->>Client: 201 Created + Location /books/{id} + JSON Book
```

A `POST /books` request is deserialized into `BookInput` (all fields optional), validated by `BookInput::validate` which trims text and requires non-blank `title` and `author` (returning `400` with a field-naming message otherwise), then persisted via `Db::create`. Database calls run on Tokio's blocking thread pool behind an `Arc<Mutex<Connection>>`, and the handler returns `201` with a `Location` header and the stored book as JSON. Errors are centralized in `ApiError`: DB failures become `500` (detail logged, not leaked), malformed JSON / wrong types become `400`, bad path ids `400`, unknown routes `404`, wrong methods `405`. The `?author=` list filter uses a parameterized `COLLATE NOCASE` equality match, so it is case-insensitive and not SQL-injectable.
