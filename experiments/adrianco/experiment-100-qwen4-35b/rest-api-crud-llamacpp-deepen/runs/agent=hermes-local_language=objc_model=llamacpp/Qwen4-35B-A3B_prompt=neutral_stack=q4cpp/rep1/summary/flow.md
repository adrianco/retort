# Flow

```mermaid
sequenceDiagram
    Client->>HTTPServer: POST /books {json}
    HTTPServer->>HTTPServer: parse head/body, route "POST /books"
    HTTPServer->>BookRouter: handleCreateBook(request, response)
    BookRouter->>BookRouter: jsonObjectFromRequest (parse body)
    BookRouter->>BookStore: createBook:error:
    BookStore->>BookStore: validatedValuesFromPayload (title/author required)
    BookStore->>BookStore: sqlite3 INSERT (bound params) + bookWithId:
    BookStore-->>BookRouter: stored book {id,...}
    BookRouter-->>HTTPServer: response 201 {json}
    HTTPServer-->>Client: HTTP/1.1 201 Created {json}
```

A `POST /books` is received by the BSD-socket `HTTPServer`, which reads the request head to the blank line (handling bodies that arrive in the same packet), splits path/query, and dispatches on the exact `METHOD /path` key. `BookRouter.handleCreateBook` parses the JSON body, then `BookStore.createBook:error:` validates that `title` and `author` are non-empty, normalises optional `year`/`isbn`, inserts via a bound-parameter SQLite statement, and re-reads the row. The router maps validation failures to `400`, storage failures to `500`, and success to `201` with the created book. `/books/{id}` routes are served through a `/books/*` wildcard that extracts and digit-validates the id. DB access is serialised with `@synchronized`; each connection is closed after one response (`Connection: close`).
