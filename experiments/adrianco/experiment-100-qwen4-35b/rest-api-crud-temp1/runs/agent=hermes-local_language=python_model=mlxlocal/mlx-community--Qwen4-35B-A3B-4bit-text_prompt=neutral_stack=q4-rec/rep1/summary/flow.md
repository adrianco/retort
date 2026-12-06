# Flow

```mermaid
sequenceDiagram
    Client->>app.py: POST /books {title, author, year, isbn}
    app.py->>app.py: validate title & author present
    app.py->>sqlite3: INSERT INTO books (...)
    sqlite3-->>app.py: lastrowid
    app.py->>sqlite3: SELECT * FROM books WHERE id=?
    sqlite3-->>app.py: Row
    app.py-->>Client: 201 {json book}
```

A `POST /books` request parses JSON, checks that `title` and `author` keys are present (returning `400` if either is missing), inserts a row into the SQLite `books` table, re-selects the created row, and returns it as JSON with `201`. Each handler opens and closes its own connection via `get_db()`. Validation is key-presence only — empty-string `title`/`author` are accepted — and `app.run(debug=True)` is left enabled in the `__main__` block.
