# Flow

```mermaid
sequenceDiagram
    Client->>app.py: POST /books {title, author, year, isbn}
    app.py->>app.py: validate_book_payload(data)
    app.py->>SQLite: INSERT INTO books (...)
    SQLite-->>app.py: lastrowid
    app.py->>SQLite: SELECT * FROM books WHERE id = ?
    SQLite-->>app.py: row
    app.py-->>Client: 201 {json book}
```

A `POST /books` request is first validated by `validate_book_payload()`, which requires non-empty string `title` and `author` and type-checks optional `year`/`isbn`; a failure raises `ValidationError` and is returned as `400 {"error": ...}`. On success the handler gets a per-request SQLite connection from Flask's `g` (opened lazily by `get_db()`, closed in `teardown_appcontext`), inserts the row, re-reads it by `lastrowid`, and returns it as `201` JSON. Persistence is real SQLite on disk (`books.db`); no ORM, no pagination.
