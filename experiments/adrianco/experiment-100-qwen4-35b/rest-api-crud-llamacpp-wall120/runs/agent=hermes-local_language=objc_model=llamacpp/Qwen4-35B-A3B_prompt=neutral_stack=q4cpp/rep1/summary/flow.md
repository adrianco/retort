# Flow

```mermaid
sequenceDiagram
    Client->>HTTPServer: POST /books {json}
    HTTPServer->>BookAPI: handleMethod:path:query:body:
    BookAPI->>BookAPI: JSONBodyFromData + extractFieldsFromJSON (validate title/author)
    BookAPI->>BookStore: insertBookWithTitle:author:year:isbn:error:
    BookStore->>BookStore: dispatch_sync(serial queue) + sqlite3 prepared INSERT
    BookStore-->>BookAPI: new rowid
    BookAPI->>BookStore: bookWithIdentifier:
    BookStore-->>BookAPI: Book
    BookAPI-->>HTTPServer: 201 + Location header + {json}
    HTTPServer-->>Client: 201 Created
```

A `POST /books` request is parsed by `HTTPServer` (request line, headers, Content-Length body) and dispatched to `BookAPI handleMethod:path:query:body:`. The router parses the JSON body, validates that `title` and `author` are non-empty after whitespace trimming (returning 400 otherwise), and optionally coerces `year` (number or numeric string) and `isbn` (string). It then calls `BookStore insertBookWithTitle:...`, which binds a parameterized SQLite `INSERT` on a dedicated serial dispatch queue (a single `SQLITE_OPEN_FULLMUTEX` connection), re-reads the row, and returns a 201 response carrying a `Location: /books/{id}` header and the created book as JSON. Input is validated, SQL is fully parameterized (no injection), errors map to appropriate status codes (400/404/405/500), and all DB access is serialized for thread safety.
