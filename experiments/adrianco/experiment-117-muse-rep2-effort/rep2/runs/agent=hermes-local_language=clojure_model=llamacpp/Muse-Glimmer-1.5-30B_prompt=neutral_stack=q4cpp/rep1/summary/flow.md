# Flow

```mermaid
sequenceDiagram
    Client->>handlers.clj: POST /books {json}
    handlers.clj->>handlers.clj: wrap-parse-body (slurp + parse JSON)
    handlers.clj->>handlers.clj: validate-book! (title/author required)
    handlers.clj->>db.clj: create-book! spec params
    db.clj->>SQLite: INSERT + SELECT last_insert_rowid()
    SQLite-->>db.clj: row
    db.clj-->>handlers.clj: book row
    handlers.clj-->>Client: 201 {json} + Location: /books/{id}
```

A `POST /books` request flows through `wrap-parse-body`, which slurps the request body and parses it as JSON (returning `400 malformed JSON` on parse failure, or an empty param map on an empty body). `validate-book!` then rejects the request with `400` if `title` or `author` is blank, or if `year`/`isbn` have the wrong type. On success, `db/create-book!` runs the INSERT inside a JDBC transaction and reads the row back via `last_insert_rowid()`, and the handler returns `201` with the serialized book and a `Location` header. Errors are caught by `wrap-exceptions`, which returns `500` and prints the stack trace to stderr. Input validation, typed-field checks, malformed-JSON handling, and a catch-all 404 route are all present.
