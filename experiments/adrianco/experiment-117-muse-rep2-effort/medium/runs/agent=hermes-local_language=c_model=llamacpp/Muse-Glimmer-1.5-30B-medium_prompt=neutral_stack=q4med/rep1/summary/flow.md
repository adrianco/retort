# Flow

```mermaid
sequenceDiagram
    Client->>server.c: POST /books {title,author,...}
    server.c->>server.c: handle_connection (parse request line, headers, body)
    server.c->>server.c: handle_create → jobj_parse(body)
    server.c->>server.c: require_string("title"), require_string("author")
    server.c->>db.c: db_create(title, author, year, isbn)
    db.c->>db.c: INSERT INTO books (prepared stmt)
    db.c-->>server.c: new id
    server.c->>db.c: db_get(id)
    db.c-->>server.c: book_t
    server.c->>db.c: book_to_json(book)
    db.c-->>server.c: JSON string
    server.c-->>Client: 201 {json}
```

A `POST /books` request is read off the socket by `handle_connection`, which splits the request line, resolves `Content-Length`/chunked bodies, and dispatches on path+method. `handle_create` parses the JSON body with the in-tree parser, enforces that `title` and `author` are present non-blank strings (else `400`), accepts optional typed `year`/`isbn`, inserts via a parameterized SQLite statement, reads the row back, serializes it, and returns `201`. The server is synchronous and single-connection (serial `accept`/`handle`/`close` loop); SQL uses bound parameters throughout and the `?author=` LIKE filter escapes `%`/`_`/`\` wildcards.
