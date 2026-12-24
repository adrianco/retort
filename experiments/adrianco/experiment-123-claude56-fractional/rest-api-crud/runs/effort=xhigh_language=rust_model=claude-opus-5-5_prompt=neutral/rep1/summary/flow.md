# Flow

```mermaid
sequenceDiagram
    Client->>handlers.rs: POST /books {title, author, ...}
    handlers.rs->>validation.rs: parse_new_book(body)
    validation.rs-->>handlers.rs: NewBook | ApiError(400)
    handlers.rs->>db.rs: spawn_blocking(db.create(&new_book))
    db.rs->>SQLite: INSERT ... RETURNING
    SQLite-->>db.rs: row
    db.rs-->>handlers.rs: Book
    handlers.rs-->>Client: 201 Created + Location + {json}
```

A `POST /books` request reads the raw body as `Bytes`, parses and validates it with
`validation.rs:parse_new_book` (title and author required, non-blank; year and isbn
optional with range/format checks), then runs the blocking `Db::create` on
`tokio::task::spawn_blocking` so the async runtime is never blocked on SQLite I/O. The
insert uses `RETURNING` to get the generated id and server-side timestamps in one
statement, and the handler responds `201 Created` with a `Location: /books/{id}` header.
Notable: field validation collects *all* errors at once rather than failing on the first;
the author filter and update both escape SQL `LIKE` wildcards / use `COALESCE`+flag
columns to distinguish "absent" from "set to null"; connection-mutex poisoning is
recovered rather than propagated.
