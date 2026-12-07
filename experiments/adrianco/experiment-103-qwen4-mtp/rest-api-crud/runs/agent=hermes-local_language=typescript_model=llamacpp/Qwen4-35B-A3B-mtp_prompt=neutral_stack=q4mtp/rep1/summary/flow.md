# Flow

```mermaid
sequenceDiagram
    Client->>app.ts: POST /books {title, author, year, isbn}
    app.ts->>app.ts: validateBookInput(body)
    app.ts->>store.ts: store.create(input)
    store.ts->>SQLite: INSERT INTO books ...
    SQLite-->>store.ts: lastInsertRowid
    store.ts->>SQLite: SELECT ... WHERE id = ?
    SQLite-->>store.ts: row
    store.ts-->>app.ts: Book
    app.ts-->>Client: 201 + Location /books/{id} {json}
```

A `POST /books` request is parsed by `express.json()`, validated by `validateBookInput` (title and author required non-empty strings; year must be an integer; isbn a non-empty string), then persisted via `BookStore.create`, which inserts the row and reads it back to return the generated id. The response is `201` with a `Location` header and the JSON body. Validation failures short-circuit to `400` with an `errors` array; malformed JSON is caught by the central error handler and returned as `400`.
