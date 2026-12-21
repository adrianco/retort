# Flow

```mermaid
sequenceDiagram
    Client->>main.m: POST /books {json}
    main.m->>main.m: parse headers + Content-Length body
    main.m->>BookAPI: handleMethod:path:queryString:body:
    BookAPI->>BookAPI: parseJSONBody + validate title/author
    BookAPI->>BookStore: createBookWithTitle:author:year:isbn:
    BookStore->>BookStore: INSERT (prepared stmt) + SELECT row back
    BookStore-->>BookAPI: Book dictionary
    BookAPI-->>main.m: {status:201, jsonObject:Book}
    main.m-->>Client: HTTP/1.1 201 Created {json}
```

A `POST /books` request is read off the socket in `main.m` (headers to the blank line, then `Content-Length` bytes of body), split into method/path/query, and dispatched to `BookAPI -handleMethod:...`. The handler parses the JSON body, rejects a missing or blank `title`/`author` with `400`, validates optional `year` (must be an integer, booleans rejected) and `isbn` (non-empty string), then calls `BookStore -createBookWithTitle:...`, which inserts via a prepared statement under an `NSRecursiveLock` and reads the stored row back. The handler returns `{status:201, jsonObject:book}`, which `main.m` serializes to a JSON HTTP response. Notable: validation and routing are deliberately socket-free so the handler is unit-tested directly; store access is serialized with a lock; the `author` filter uses SQL `LIKE` with `ESCAPE '\'`; the HTTP server is single-threaded and synchronous (one connection at a time, `Connection: close`).
