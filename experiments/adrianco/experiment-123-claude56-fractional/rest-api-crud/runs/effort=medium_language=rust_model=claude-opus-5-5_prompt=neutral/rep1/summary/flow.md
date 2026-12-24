# Flow

```mermaid
sequenceDiagram
    Client->>lib.rs: POST /books {title, author, year, isbn}
    lib.rs->>BookInput: parse_body() -> validate()
    BookInput-->>lib.rs: Ok(ValidBook) | Err(422)
    lib.rs->>Db: create(&ValidBook)
    Db->>SQLite: INSERT INTO books ... (Arc<Mutex<Connection>>)
    SQLite-->>Db: last_insert_rowid()
    Db-->>lib.rs: Book
    lib.rs-->>Client: 201 {json Book}
```

A `POST /books` request is deserialized into `BookInput`; a malformed JSON body short-circuits to `400`, and `validate()` returns `422` with a `details` array if `title` or `author` is blank (also range-checks `year` and ISBN-10/13 shape). On success the handler calls `Db::create`, which locks the shared `Arc<Mutex<Connection>>`, inserts the row, and returns the persisted `Book` with its new id as `201`. Persistence is real SQLite (`rusqlite` bundled); the server binary uses a file DB while tests use `Db::in_memory()`. DB access is synchronous behind a `Mutex` inside async handlers (poisoned-lock recovery via `into_inner`).
