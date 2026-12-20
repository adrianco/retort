# Flow

```mermaid
sequenceDiagram
    Client->>app.ts: POST /books {title, author, year, isbn}
    app.ts->>app.ts: express.json() parse + field validation
    app.ts->>store.ts: store.create(input)
    store.ts->>sqlite: INSERT INTO books ...
    sqlite-->>store.ts: lastInsertRowid
    store.ts->>sqlite: SELECT * WHERE id = ?
    sqlite-->>store.ts: row
    store.ts-->>app.ts: Book
    app.ts-->>Client: 201 {Book as JSON}
```

A `POST /books` request is JSON-parsed by `express.json()`, then validated: `title` and `author` must be non-empty strings, `year` (if present) an integer, `isbn` (if present) a non-empty string; any failure returns `400 {error}`. On success the handler calls `store.create`, which performs a parameterised `INSERT` and reads the row back by `lastInsertRowid`, returning a typed `Book` serialised as JSON with status 201. Validation is centralised in small helper predicates; the list route adds a case-insensitive `LIKE` filter with escaped metacharacters; persistence is a real embedded SQLite DB (`:memory:` in tests). Notable: graceful SIGINT/SIGTERM shutdown, dedicated JSON parse-error middleware, and `id` parsing that rejects non-numeric paths with 404.
