# Flow

```mermaid
sequenceDiagram
    Client->>core.clj: POST /books {title,author,...}
    core.clj->>core.clj: parse-json-body
    core.clj->>core.clj: validate-book (title/author required)
    core.clj->>db.clj: add-book! db-spec params
    db.clj->>SQLite: INSERT INTO books
    SQLite-->>db.clj: last_insert_rowid()
    db.clj-->>core.clj: {:id ... :title ...}
    core.clj-->>Client: 201 {json}
```

A `POST /books` request has its body parsed from JSON, is validated (`title` and
`author` must be non-empty, else `400`), and on success is inserted via
`db/add-book!`, which returns the new row with its auto-generated `id` echoed back as
`201 {json}`. Routing is done by a single `cond` in `make-app` rather than a routing
DSL; `extract-book-id` pulls the id from the URI with the regex `/books/(\d+)`. There
is no error handling around DB exceptions — e.g. a duplicate `isbn` (UNIQUE) or an
update body containing unknown columns would surface as an unhandled `500`.
