# Flow

```mermaid
sequenceDiagram
    Client->>app.py: POST /books {title, author, year, isbn}
    app.py->>app.py: parse_json_body() (silent, 400 on bad JSON)
    app.py->>app.py: validate_book_payload() (title/author required)
    app.py->>BookStore: create(cleaned)
    BookStore->>SQLite: INSERT ... + SELECT by lastrowid
    SQLite-->>BookStore: row
    BookStore-->>app.py: book dict
    app.py-->>Client: 201 {json book}
```

A `POST /books` request is parsed with `request.get_json(silent=True)` (malformed JSON → 400), validated by `validate_book_payload` (title/author required non-empty strings; `year` must be an int with bool explicitly rejected; `isbn` must be a non-empty string if present), then inserted through `BookStore.create`, which holds an `RLock` around the SQLite connection and returns the freshly-read row as JSON with status 201. Reads and writes are serialized by the lock so the threaded Flask dev server can share one connection; the author filter is applied in SQL with `LOWER(...)` for case-insensitive exact matching.
