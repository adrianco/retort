# Flow

```mermaid
sequenceDiagram
    Client->>app.ts: POST /books {title, author, year, isbn}
    app.ts->>validation.ts: parseCreateBody(req.body)
    validation.ts-->>app.ts: {ok:true, value:NewBook} | {ok:false, errors}
    app.ts->>db.ts: store.create(NewBook)
    db.ts->>db.ts: INSERT INTO books ...; read back by lastInsertRowid
    db.ts-->>app.ts: Book
    app.ts-->>Client: 201 {json Book} + Location: /books/{id}
```

A request to `POST /books` is parsed by `express.json()`, validated/normalised by `validation.ts:parseCreateBody` (title and author required, non-empty after trim; year coerced to integer; isbn a non-empty string), then persisted by `db.ts:BookStore.create`, which inserts into SQLite and reads the row back to return the generated id. On validation failure the handler returns `400` with the joined error messages before touching the store. Input validation, id parsing (positive-integer guard), per-route 404 handling, a JSON fallthrough 404, and a central error handler (malformed JSON → 400, else 500) are all present — this is a thorough, defensively-written implementation with no obvious gaps.
