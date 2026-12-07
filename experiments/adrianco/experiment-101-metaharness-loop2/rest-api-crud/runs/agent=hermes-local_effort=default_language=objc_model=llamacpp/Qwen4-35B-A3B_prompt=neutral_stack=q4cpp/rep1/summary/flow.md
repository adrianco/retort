# Flow

```mermaid
sequenceDiagram
    Client->>HTTPServer: POST /books {title,author,...}
    HTTPServer->>BookAPI: handleRequest(req,res)
    BookAPI->>Book: bookFromJSONObject:error:
    Book-->>BookAPI: Book | validation error
    BookAPI->>BookStore: createBook:error:
    BookStore->>BookStore: dispatch_sync(serial queue) → sqlite3 INSERT
    BookStore-->>BookAPI: Book (with generated id)
    BookAPI-->>HTTPServer: 201 {book}
    HTTPServer-->>Client: 201 application/json
```

A `POST /books` is parsed by the socket server into an `HTTPRequest` and dispatched to `BookAPI`. The JSON body is validated by `Book bookFromJSONObject:` (title and author required, trimmed; year must be an integer if present); failures short-circuit to `400`. A valid book is inserted through `BookStore`, which serializes every DB operation onto a private serial dispatch queue (guarding the single `sqlite3*` handle) and returns the row with its autoincrement id. The handler echoes the created book as `201`. Error handling is explicit throughout (storage failure → `500`, missing id → `404`, malformed id → `400`); DB access is synchronous but queue-isolated.
