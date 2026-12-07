# Flow

```mermaid
sequenceDiagram
    Client->>lib.rs: POST /books {title, author, year, isbn}
    lib.rs->>book.rs: parse_body -> validate(BookInput)
    book.rs-->>lib.rs: ValidBook (or AppError::Validation 400)
    lib.rs->>db.rs: with_store -> Store::insert(ValidBook)
    db.rs-->>lib.rs: Book {id, ...} (or Conflict on dup isbn)
    lib.rs-->>Client: 201 Created + Location: /books/{id} + {json}
```

A `POST /books` request is read as raw `Bytes`, deserialized into `BookInput` and run through `validate`, which trims and requires `title`/`author`, range-checks `year` (1–9999), and checksum-validates the ISBN, collecting **all** errors rather than the first. On success the handler takes the shared `Mutex<Store>` lock and inserts into SQLite, returning `201` with a `Location` header and the persisted book as JSON. Notable: persistence is serialized through a single `Mutex<Store>` (one connection, not a pool); ISBN is normalized (hyphens stripped) and enforced UNIQUE at the DB layer, surfacing as `409 Conflict`; input validation is thorough and exceeds the spec's "title and author required" minimum.
