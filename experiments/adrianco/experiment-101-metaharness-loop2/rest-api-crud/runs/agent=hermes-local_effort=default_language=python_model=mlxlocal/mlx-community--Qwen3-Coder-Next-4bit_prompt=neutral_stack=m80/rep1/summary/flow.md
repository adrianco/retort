# Flow

```mermaid
sequenceDiagram
    Client->>app.py: POST /books {title, author, year, isbn}
    app.py->>app.py: validate title & author present
    alt missing title/author
        app.py-->>Client: 400 {error}
    else valid
        app.py->>SQLite: get_db() + INSERT INTO books
        SQLite-->>app.py: lastrowid
        app.py-->>Client: 201 {id, title, author, year, isbn}
    end
```

A request to `POST /books` parses the JSON body, rejects it with 400 if `title` or `author` is missing, otherwise opens a per-request SQLite connection via `get_db()` (cached on Flask's `g`, closed in `teardown_appcontext`), inserts the row with a UTC `created_at` timestamp, and returns the created record with its new id and a 201 status. Reads use a parameterised `SELECT`; `?author=` applies an exact-match `WHERE author = ?` filter. Validation is limited to presence of `title`/`author` on create; `year`/`isbn` are optional and untyped.
