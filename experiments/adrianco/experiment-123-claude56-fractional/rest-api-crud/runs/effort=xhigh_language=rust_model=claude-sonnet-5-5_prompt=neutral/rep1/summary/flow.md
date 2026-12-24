# Flow

```mermaid
sequenceDiagram
    Client->>handlers.rs: POST /books {title, author, year, isbn}
    handlers.rs->>models.rs: BookInput::from_json(body)
    models.rs-->>handlers.rs: Ok(BookInput) | Err(ApiError 400)
    handlers.rs->>db.rs: Db::insert(input)
    db.rs->>db.rs: spawn_blocking: INSERT INTO books
    db.rs-->>handlers.rs: Book {id, ...}
    handlers.rs-->>Client: 201 {json} + Location: /books/{id}
```

A request to `POST /books` is read as raw bytes, parsed and validated by
`BookInput::from_json` (which collects every field problem and returns `400`
with a `{"error":"validation failed","details":[...]}` body on failure).
A valid input is inserted via `Db::insert`, which runs the SQLite write on
tokio's blocking pool behind a shared mutex, then returns the persisted `Book`
as `201` JSON with a `Location` header. Validation covers required/non-blank
`title` and `author`, an integer `year` within `0..=9999`, length caps, and a
64 KiB body limit; errors and unknown routes/methods all return structured JSON
with the matching status code. No authentication or pagination is implemented
(neither was asked for).
