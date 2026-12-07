# Flow

```mermaid
sequenceDiagram
    Client->>HTTPServer: POST /books {json}
    HTTPServer->>HTTPParser: parse(buffer)
    HTTPParser-->>HTTPServer: HTTPRequest
    HTTPServer->>Router: route(request)
    Router->>BookRoutes: handleCreateBook(request)
    BookRoutes->>BookRoutes: parseNewBook(body) (validate title/author)
    BookRoutes->>BookRepository: create(title,author,year,isbn)
    BookRepository->>BookRepository: INSERT on serial queue
    BookRepository-->>BookRoutes: Book(id,...)
    BookRoutes-->>Client: 201 {json} + Location
```

A `POST /books` is read off a POSIX socket by `HTTPServer`, parsed incrementally by `HTTPParser`, and dispatched by `Router` to `handleCreateBook`. The handler validates the body (`title`/`author` required non-empty strings; `year` must be an integer, rejecting JSON booleans; `isbn` optional) and calls `BookRepository.create`, which runs a parameterized `INSERT` on a serial `DispatchQueue` guarding the single SQLite connection, then returns the new row with its autoincrement id. The response is JSON with status 201 and a `Location` header. Notable: zero external dependencies (hand-rolled HTTP/1.1 server on POSIX sockets, SQLite via the system `SQLite3` module); `author` filtering escapes LIKE wildcards so user input matches literally; partial `PUT` updates distinguish absent vs explicit-`null` fields via `UpdateField`.
