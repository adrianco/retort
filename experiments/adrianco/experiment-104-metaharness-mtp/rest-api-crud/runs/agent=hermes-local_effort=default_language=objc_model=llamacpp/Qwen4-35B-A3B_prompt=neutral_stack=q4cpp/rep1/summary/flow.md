# Flow

```mermaid
sequenceDiagram
    Client->>HTTPServer.m: POST /books {title,author,...}
    HTTPServer.m->>HTTPServer.m: read socket, frame by Content-Length
    HTTPServer.m->>BookAPI.m: handle: (HTTPRequest)
    BookAPI.m->>BookAPI.m: parse JSON body
    BookAPI.m->>BookStore.m: createBook:error:
    BookStore.m->>BookStore.m: validate title/author, bind + sqlite3_step INSERT
    BookStore.m-->>BookAPI.m: stored Book (with id)
    BookAPI.m-->>HTTPServer.m: 201 + Location header + JSON body
    HTTPServer.m-->>Client: HTTP/1.1 201 Created
```

A request is read off a BSD socket on a per-connection detached thread, framed by `Content-Length`, and turned into an `HTTPRequest`. `BookAPI handle:` dispatches by path/method, parses the JSON body, and calls `BookStore createBook:` which validates that `title` and `author` are non-empty strings (rejecting with a 400-mapped error otherwise) before a parameterized SQLite `INSERT`. The stored row is read back and serialized as a `201 Created` JSON response with a `Location: /books/{id}` header. Notable: the store is lock-guarded (`NSLock`) so it is safe across the server's connection threads; request IDs are validated as positive integers (garbage → 400); handler exceptions are caught and mapped to 400 rather than crashing the connection thread.
