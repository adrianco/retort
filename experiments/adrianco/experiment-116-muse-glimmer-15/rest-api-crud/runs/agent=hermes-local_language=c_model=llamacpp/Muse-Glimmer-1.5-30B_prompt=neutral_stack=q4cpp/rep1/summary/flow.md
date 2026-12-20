# Flow

```mermaid
sequenceDiagram
    Client->>main.c: POST /books {title,author,...}
    main.c->>main.c: read_request() parse line/headers/body
    main.c->>main.c: route() match /books + POST
    main.c->>main.c: handle_create() parse_body/parse_input
    main.c->>db.c: db_create(title,author,year,isbn)
    db.c->>SQLite: INSERT (parameterized)
    SQLite-->>db.c: last_insert_rowid
    db.c-->>main.c: id
    main.c-->>Client: 201 {id,title,author,year,isbn}
```

A request is read off a blocking socket by `read_request()`, which parses the request line, honours `Content-Length` (and `Expect: 100-continue`), and splits path from query string. `route()` dispatches on method+path. For `POST /books`, `handle_create()` validates that `title` and `author` are non-empty strings (rejecting with `400` otherwise), inserts via a parameterized `db_create()`, and returns the created book as `201` JSON. Each connection serves exactly one request and is then closed (`Connection: close`); the server is single-threaded and blocking. Input validation is thorough (type-checks `year`/`isbn`, rejects fractional years); SQL is parameterized throughout, so there is no injection surface.
