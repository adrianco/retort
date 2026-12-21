# Flow

```mermaid
sequenceDiagram
    Client->>core.clj: POST /books {json}
    core.clj->>core.clj: parse-body (slurp + Cheshire parse)
    core.clj->>handlers.clj: handle-create spec request
    handlers.clj->>handlers.clj: validate-book body
    handlers.clj->>db.clj: insert-book! spec book
    db.clj->>db.clj: jdbc insert! + SELECT last_insert_rowid()
    db.clj-->>handlers.clj: created row
    handlers.clj-->>Client: 201 {json} + Location header
```

A `POST /books` request flows through `parse-body`, which slurps the body and parses it with Cheshire (malformed JSON → `400`). `handle-create` calls `validate-book`, which rejects a non-map body, blank/non-string `title` or `author`, non-integer `year`, and non-string `isbn` with `400`. On success `db/insert-book!` runs the insert inside a JDBC transaction and re-reads the row via `last_insert_rowid()`, and the handler returns `201` with the serialized book and a `Location: /books/{id}` header. Routes return JSON with appropriate status codes; the whole stack is wrapped by `wrap-exceptions`, which turns any uncaught error into a `500` JSON body.
