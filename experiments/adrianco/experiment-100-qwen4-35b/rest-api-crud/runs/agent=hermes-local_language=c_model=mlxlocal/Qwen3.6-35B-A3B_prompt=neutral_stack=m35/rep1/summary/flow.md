# Flow

```mermaid
sequenceDiagram
    Client->>app.c: POST /books {json}
    app.c->>app.c: parse_request() -> method, path, body
    app.c->>app.c: handle_create_book() -> cJSON_Parse + validate title/author
    app.c->>SQLite: INSERT INTO books (...)
    SQLite-->>app.c: last_insert_rowid
    app.c->>SQLite: SELECT * FROM books WHERE id = ?
    SQLite-->>app.c: row
    app.c-->>Client: 201 {book json}
```

A request is read off the socket by `parse_request`, which splits the request line into method/path/query and reads the body using the `Content-Length` header. `handle_request` dispatches on exact path match (`/health`, `/books`, prefix `/books/`). For `POST /books`, `handle_create_book` parses the JSON body with cJSON, rejects a missing or empty `title`/`author` with `400`, inserts via a prepared statement, then re-selects the new row to echo it back with `201`. The server is single-threaded and handles one connection at a time with `Connection: close`; query-string values (e.g. the `?author=` filter) are URL-decoded in place before binding. Error paths return JSON bodies with matching HTTP status codes (`400`/`404`/`405`/`500`).
