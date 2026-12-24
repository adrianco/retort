# Flow

```mermaid
sequenceDiagram
    Client->>app.py: POST /books {title, author, year, isbn}
    app.py->>app.py: validate(body)
    app.py->>SQLite: INSERT INTO books (...)
    SQLite-->>app.py: lastrowid
    app.py-->>Client: 201 {id, title, author, year, isbn}
```

A request to `POST /books` runs `validate()` (requires non-empty string `title` and `author`; `year` must be int if present; `isbn` must be str if present), returning 400 with an error body on failure. On success it inserts a row into the SQLite `books` table and returns the created book with its id and a 201 status. Per-request connections are opened lazily via Flask's `g` and closed on app-context teardown; the table is created at app-factory time with `CREATE TABLE IF NOT EXISTS`.
