# Flow

```mermaid
sequenceDiagram
    Client->>HTTPServer: POST /books {title,author,year,isbn}
    HTTPServer->>HTTPServer: readRequest() parse line/headers/body
    HTTPServer->>BookAPIApp: handle(request)
    BookAPIApp->>BookAPIApp: jsonObject() + parseCreateFields() validate
    BookAPIApp->>BookStore: create(title,author,year,isbn)
    BookStore->>BookStore: prepared INSERT, bind params, step
    BookStore-->>BookAPIApp: Book(id,...)
    BookAPIApp-->>HTTPServer: 201 JSON + Location: /books/{id}
    HTTPServer-->>Client: HTTP/1.1 201 Created
```

A request enters `HTTPServer.handleConnection`, which reads and parses the raw request (request line, lowercased headers, Content-Length-bounded body) and calls `BookAPIApp.handle`. The router dispatches by path components and method. For create, the body is parsed as a JSON object and validated (`title`/`author` required, non-empty, string-typed; `year` integer; `isbn` string), then persisted through a prepared SQLite `INSERT`. The new row's id is returned as `201 Created` JSON with a `Location` header. Notable: the server is a hand-rolled POSIX-socket HTTP/1.1 implementation with no external dependencies; every response carries `Connection: close`; validation and distinct status codes (201/200/204/400/404/405) are handled explicitly; the `?author=` filter is a case-insensitive substring match; PUT uses merge semantics with JSON `null` clearing optional columns.
