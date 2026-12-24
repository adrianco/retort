# Flow

```mermaid
sequenceDiagram
    Client->>app.py: POST /books {title, author, year, isbn}
    app.py->>app.py: validate(data)
    app.py->>SQLite: INSERT INTO books (...)
    SQLite-->>app.py: lastrowid
    app.py->>SQLite: SELECT * FROM books WHERE id=?
    SQLite-->>app.py: row
    app.py-->>Client: 201 {book json}
```

A request to `POST /books` parses JSON with `request.get_json(silent=True)`, runs `validate()` (title and author must be non-empty strings; year must be int; isbn must be str), and on error returns `400 {errors}`. On success it inserts the row, commits, re-fetches by `lastrowid`, and returns `201` with the book JSON. The DB connection is per-request via Flask `g`, closed in `teardown_appcontext`; the `books` table is created at app construction with `CREATE TABLE IF NOT EXISTS`. Input validation and 404 handling are present throughout; no pagination (not required by the spec).
