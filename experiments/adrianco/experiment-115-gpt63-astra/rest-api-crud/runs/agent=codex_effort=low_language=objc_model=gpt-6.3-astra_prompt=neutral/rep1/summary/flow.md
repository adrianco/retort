# Flow

```mermaid
sequenceDiagram
    Client->>main.m serve(): POST /books {json}
    main.m serve()->>CFHTTPMessage: append bytes, check header/body complete
    CFHTTPMessage-->>main.m serve(): method, URL, body
    main.m serve()->>main.m route(): route(fd, method, url, body)
    main.m route()->>main.m validBook(): validate title/author/year/isbn
    main.m validBook()-->>main.m route(): YES
    main.m route()->>sqlite3: INSERT ... RETURNING *
    sqlite3-->>main.m route(): row
    main.m route()->>main.m reply(): 201 {book json}
    main.m reply()-->>Client: HTTP/1.1 201 Created
```

A connection is read in up to 8 KiB chunks into a `CFHTTPMessage` until the header and declared `Content-Length` body are complete (chunked transfer is rejected, requests over 1 MiB return 413). `route()` dispatches on method+path: `/health` short-circuits; `/books` with POST and `/books/{id}` with PUT run `validBook()` then an `INSERT`/`UPDATE ... RETURNING *`; GET/DELETE run the corresponding query. Rows are serialized column-by-column into an `NSDictionary` and returned as JSON via `reply()`. Each connection handles exactly one request and closes (`Connection: close`). Input validation, parameterized SQL binding, and per-connection timeouts are present; the server is single-threaded and serves one request per connection.
