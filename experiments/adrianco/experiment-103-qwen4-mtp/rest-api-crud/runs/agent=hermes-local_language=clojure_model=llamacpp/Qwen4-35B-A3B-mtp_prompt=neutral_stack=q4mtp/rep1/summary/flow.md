# Flow

```mermaid
sequenceDiagram
    Client->>core.clj: POST /books {title,author,year,isbn}
    core.clj->>handlers.clj: wrap-parse-body (parse JSON -> :body)
    handlers.clj->>handlers.clj: validate-book (title/author required)
    handlers.clj->>db.clj: insert-book! (INSERT in txn)
    db.clj->>db.clj: SELECT last_insert_rowid()
    db.clj-->>handlers.clj: new id
    handlers.clj->>db.clj: get-book id
    db.clj-->>handlers.clj: Book row
    handlers.clj-->>Client: 201 {json} + Location: /books/{id}
```

A `POST /books` request is threaded through the middleware stack
(`wrap-params` → `wrap-keyword-params` → `wrap-parse-body` → `wrap-inject-db` →
`wrap-exceptions`). `wrap-parse-body` parses the JSON body into keyword-keyed
data (returning a 400 on malformed JSON). `create-book` validates that `title`
and `author` are non-blank strings, then `db/insert-book!` performs the INSERT
inside a transaction so `last_insert_rowid()` reads back the id on the same
connection. The persisted row is re-read and returned as `201` JSON with a
`Location` header. Validation failures short-circuit to `400` before any DB
write; `wrap-exceptions` converts any unhandled error into a JSON `500`. LIKE
wildcards in the `?author=` filter are escaped so they match literally.
