# Flow

```mermaid
sequenceDiagram
    Client->>main.m: POST /books {json}
    main.m->>handleClient: read headers + Content-Length body
    handleClient->>route: method, target, body
    route->>validBook: validate title/author/year/isbn
    validBook-->>route: ok
    route->>SQLite: INSERT INTO books(...)
    SQLite-->>route: last_insert_rowid
    route->>fetchBook: SELECT by id
    fetchBook-->>route: Book row
    route-->>Client: 201 {json book}
```

A request is read from a blocking socket (5s recv timeout) until the `\r\n\r\n` header terminator, with a 1 MiB cap; `Content-Length` is validated (single header, digits only) and the body is read exactly. `route()` dispatches on path and method. For `POST /books`, `validBook()` enforces non-empty trimmed `title`/`author`, an integer `year` in 0–9999 (rejecting booleans), and a string `isbn`; the row is inserted via a prepared statement with `SQLITE_TRANSIENT` binds, then re-fetched and returned as JSON with 201. Each connection is handled synchronously and closed (`Connection: close`). Notable: single-threaded accept loop; `Transfer-Encoding` is explicitly rejected (no chunked parsing); PUT replaces all fields (omitted optional fields reset to null).
