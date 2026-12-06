# Flow

```mermaid
sequenceDiagram
    Client->>http_server.c: POST /books (JSON body)
    http_server.c->>app.c: app_handle(req)
    app.c->>app.c: validate_book() — title/author required
    app.c->>db.c: db_add(title, author, year, isbn)
    db.c->>SQLite: INSERT ... RETURNING id
    SQLite-->>db.c: new id
    db.c-->>app.c: id
    app.c->>db.c: db_get(id) — read back
    db.c-->>app.c: db_book
    app.c-->>http_server.c: 201 {book json}
    http_server.c-->>Client: 201 Created
```

A `POST /books` request is accepted by the threaded HTTP server (`http_server.c`),
which frames the body by `Content-Length` and dispatches to `app_handle`. The app
validates the JSON payload (`title` and `author` must be present, string, and
non-blank; `year` must be an integer if present; `isbn` a string if present),
inserts via a parameterized SQLite statement under a process-wide mutex that
serialises DB access across request threads, re-reads the inserted row, and returns
it as JSON with status 201. Validation failures short-circuit to 400 before any DB
access. Notable: SQLite access is serialised with a single `pthread_mutex` rather
than per-connection handles; the JSON parser and HTTP server are hand-rolled with no
third-party dependencies beyond `libsqlite3`.
