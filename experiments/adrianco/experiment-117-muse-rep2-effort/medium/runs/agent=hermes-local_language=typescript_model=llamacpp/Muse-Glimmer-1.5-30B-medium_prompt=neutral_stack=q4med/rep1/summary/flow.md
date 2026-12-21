# Flow

```mermaid
sequenceDiagram
    Client->>app.ts: POST /books {title, author, year, isbn}
    app.ts->>app.ts: express.json() parse + validateBody()
    app.ts->>store.ts: store.create({title, author, year, isbn})
    store.ts->>store.ts: INSERT INTO books (prepared stmt)
    store.ts->>store.ts: getById(lastInsertRowid)
    store.ts-->>app.ts: Book
    app.ts-->>Client: 201 {json Book}
```

A `POST /books` request is JSON-parsed by `express.json()`, then `validateBody` enforces that `title` and `author` are non-empty strings (and that `year` is an integer and `isbn` a non-empty string when present), returning `400` otherwise. On success the handler calls `store.create`, which runs a prepared `INSERT` and reads the row back by its new id, returning the full `Book` as `201`. Persistence is real SQLite (`node:sqlite`), the store is injected into the app so tests can use a `:memory:` database, and errors (malformed JSON, unknown routes) resolve to JSON bodies rather than HTML.
