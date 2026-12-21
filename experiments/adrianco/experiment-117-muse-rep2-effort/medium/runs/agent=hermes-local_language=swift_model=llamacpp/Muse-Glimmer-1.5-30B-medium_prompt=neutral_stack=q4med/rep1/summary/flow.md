# Flow

```mermaid
sequenceDiagram
    Client->>HTTPServer: POST /books {title,author,...}
    HTTPServer->>BookRouter: handle(HTTPRequest)
    BookRouter->>BookInput: decodeInput + validated()
    BookInput-->>BookRouter: Result<Book>
    BookRouter->>BookStore: create(book)
    BookStore->>SQLite: INSERT + last_insert_rowid
    SQLite-->>BookStore: id
    BookStore-->>BookRouter: Book (with id)
    BookRouter-->>Client: 201 {json}
```

A `POST /books` is read off a raw POSIX socket, parsed into an `HTTPRequest`, and dispatched by `BookRouter.handle`. The body is JSON-decoded into `BookInput` and validated (title and author required, year range-checked); failures return 400. On success the book is inserted into SQLite on a serial `DispatchQueue`, and the created row (with its new id) is returned as 201 JSON. Persistence is real SQLite (file or `:memory:`), access is serialized through one queue, and each client connection is handled on its own thread. No pagination; author filtering is a substring `LIKE` match.
