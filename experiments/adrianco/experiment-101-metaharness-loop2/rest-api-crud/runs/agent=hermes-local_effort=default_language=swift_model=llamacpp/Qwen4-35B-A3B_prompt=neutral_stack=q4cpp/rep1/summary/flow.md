# Flow

```mermaid
sequenceDiagram
    Client->>HTTPServer: POST /books {title, author, ...}
    HTTPServer->>HTTPRequestParser: parse(bytes)
    HTTPRequestParser-->>HTTPServer: HTTPRequest
    HTTPServer->>BookRouter: handle(request)
    BookRouter->>BookRouter: validatedInput(body)
    BookRouter->>BookStore: create(title, author, year, isbn)
    BookStore->>BookStore: sqlite3 INSERT (serialized queue)
    BookStore-->>BookRouter: Book(id, ...)
    BookRouter-->>HTTPServer: HTTPResponse 201 + Location
    HTTPServer-->>Client: 201 {json book}
```

A connection's bytes are accumulated and fed to `HTTPRequestParser.parse`, which frames the request by `Content-Length` and returns a parsed `HTTPRequest`. `BookRouter.handle` dispatches on path segments and method; for `POST /books` it validates the JSON body (rejecting missing/blank `title` or `author` with `400`), persists via `BookStore` on its serialized SQLite queue, and returns `201` with a `Location` header. Errors are modelled as `APIError` and mapped to the appropriate status code; the router never throws out to the server. Notable: the stack is dependency-free (Network.framework + libsqlite3 + Foundation), the router is fully testable without sockets, and DB access is serialized on a private dispatch queue for thread safety.
