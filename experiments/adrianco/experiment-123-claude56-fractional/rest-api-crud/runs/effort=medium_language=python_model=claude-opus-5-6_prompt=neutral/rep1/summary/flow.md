# Flow

```mermaid
sequenceDiagram
    Client->>app.py: POST /books {title, author, year, isbn}
    app.py->>app.py: parse_book() validate fields
    app.py->>SQLite: INSERT INTO books (...)
    SQLite-->>app.py: lastrowid
    app.py-->>Client: 201 {id, ...} + Location header
```

A `POST /books` request is validated by `parse_book()`, which enforces required
non-blank `title`/`author`, integer `year` in 0–9999, and valid Unicode text;
validation failures raise `ValidationError` and return a 400 with a per-field
`details` object. On success the row is inserted via a parameterized query, the
connection is committed, and a 201 is returned with the new `id` and a `Location`
header. DB connections are opened per request through Flask's `g` and closed on
teardown. Notable: substring+case-insensitive author filtering via a registered
`casefold` function, a DB-probing `/health` (503 on failure), and parameterized
queries throughout (SQL-injection probe is covered by a test).
