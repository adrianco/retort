# Flow

```mermaid
sequenceDiagram
    Client->>app.py: POST /books {title, author, year, isbn}
    app.py->>app.py: _read_json() + validate_book()
    app.py->>BookStore: create(cleaned)
    BookStore->>SQLite: INSERT INTO books (...)
    SQLite-->>BookStore: lastrowid
    BookStore->>SQLite: SELECT * WHERE id=?
    SQLite-->>BookStore: row
    BookStore-->>app.py: book dict
    app.py-->>Client: 201 {json book}
```

A `POST /books` request is read and parsed as JSON, then `validate_book` enforces that `title` and `author` are non-empty strings and that optional `year`/`isbn` are well-typed (returning 400 on any failure). The handler inserts the row through a per-store `threading.RLock`-guarded `sqlite3` connection, re-reads the inserted row, and returns it as JSON with 201. Persistence is a real SQLite file (default `books.db`, overridable via `BOOKS_DB`/`DATABASE_PATH`), so data survives a restart. The server is a stdlib `ThreadingHTTPServer` with `HTTP/1.1` and explicit `Content-Length` handling — no third-party framework.
