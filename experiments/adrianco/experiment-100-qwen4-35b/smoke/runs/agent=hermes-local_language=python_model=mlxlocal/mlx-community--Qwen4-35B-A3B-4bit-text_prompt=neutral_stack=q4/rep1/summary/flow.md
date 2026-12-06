# Flow

```mermaid
sequenceDiagram
    Client->>routes.py: POST /books {title, author, year, isbn}
    routes.py->>routes.py: _clean_payload() validate (required title/author)
    routes.py->>db.py: get_db()
    db.py-->>routes.py: sqlite3.Connection (per-request, on g)
    routes.py->>db.py: INSERT INTO books ...; commit
    routes.py->>db.py: SELECT * FROM books WHERE id = lastrowid
    db.py-->>routes.py: row
    routes.py-->>Client: 201 {id, title, author, year, isbn}
```

A `POST /books` request first passes through `_clean_payload`, which rejects a
non-object body, unknown fields, missing/empty `title` or `author`, and a
non-integer `year` — any of which short-circuits to a `400` JSON error. On
success the handler obtains the per-request SQLite connection (opened lazily on
Flask's `g` and torn down at app-context teardown), inserts the row, commits,
re-reads the inserted row, and returns it as JSON with `201`. Reads use the same
connection pattern; `PUT` builds a partial `UPDATE` from only the supplied
fields; `DELETE` returns the removed record. Connection-per-request with explicit
commits — no ORM, no connection pool.
