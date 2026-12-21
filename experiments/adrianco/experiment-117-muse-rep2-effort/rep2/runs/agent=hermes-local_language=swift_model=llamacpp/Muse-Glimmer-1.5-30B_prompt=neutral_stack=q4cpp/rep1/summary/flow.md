# Flow

```mermaid
sequenceDiagram
    Client->>HTTPServer: POST /books {json}
    HTTPServer->>HTTPServer: readRequest() parse method/path/query/body
    HTTPServer->>BookRouter: handle(POST, /books, body)
    BookRouter->>BookValidation: validate(BookInput)
    BookValidation-->>BookRouter: .success(title, author, ...)
    BookRouter->>BookStore: create(...)
    BookStore-->>BookRouter: Book(id)
    BookRouter-->>HTTPServer: HTTPResponse(201, JSON)
    HTTPServer-->>Client: 201 Created {book}
```

A `POST /books` request is read off the POSIX socket by `HTTPServer.readRequest` (header/body split on `\r\n\r\n`, honouring `Content-Length`), then dispatched to `BookRouter.handle`. The router decodes the JSON body into `BookInput`, runs `BookValidation.validate` (required non-empty title/author, year 0–9999), inserts via the lock-serialised `BookStore.create`, and returns `201` with the persisted `Book` as JSON. Clean separation: the router is transport-independent and is what the tests exercise directly, so the socket layer is bypassed in tests. Notable: no external dependencies (raw `SQLite3` C API + POSIX sockets), explicit statement finalisation on every path, and `SQLITE_TRANSIENT` used correctly for bound text.
