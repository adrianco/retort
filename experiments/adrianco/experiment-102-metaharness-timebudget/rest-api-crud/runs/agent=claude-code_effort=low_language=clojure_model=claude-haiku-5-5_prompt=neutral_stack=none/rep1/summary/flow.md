# Flow

```mermaid
sequenceDiagram
    Client->>handler.clj: POST /books {json}
    handler.clj->>handler.clj: wrap-params + parse JSON body
    handler.clj->>validation.clj: validate-book body
    validation.clj-->>handler.clj: {:ok book} | {:errors ...}
    handler.clj->>db.clj: insert! ds book
    db.clj->>SQLite: INSERT ... RETURNING *
    SQLite-->>db.clj: row
    db.clj-->>handler.clj: book (with :id)
    handler.clj-->>Client: 201 {json}
```

A `POST /books` request is wrapped by `wrap-params`, its JSON body slurped and parsed (malformed JSON → 400), then validated by `validation/validate-book` (title and author must be non-blank strings; year, if present, must be an integer 0–9999). On success the normalised book is inserted via next.jdbc using SQLite's `RETURNING *`, and the persisted row (including the autoincrement `id`) is returned as JSON with status 201. All routes are wrapped in a try/catch that converts uncaught exceptions to a 500 JSON error. Input validation and error handling are present; the author filter is exact-match only.
