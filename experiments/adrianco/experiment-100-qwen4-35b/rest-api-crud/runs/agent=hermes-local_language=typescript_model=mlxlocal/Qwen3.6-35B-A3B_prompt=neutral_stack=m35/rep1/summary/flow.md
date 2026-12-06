# Flow

```mermaid
sequenceDiagram
    Client->>app.ts: POST /books {title, author, year, isbn}
    app.ts->>app.ts: validate title & author (400 if missing/blank)
    app.ts->>db.ts: INSERT INTO books (prepared stmt)
    db.ts-->>app.ts: lastInsertRowid
    app.ts->>db.ts: SELECT * FROM books WHERE id = ?
    db.ts-->>app.ts: Book row
    app.ts-->>Client: 201 {Book}
```

A `POST /books` request parses the JSON body, rejects it with 400 if `title` or `author` is missing or blank, then runs a prepared `INSERT` against the SQLite `books` table via better-sqlite3, re-selects the inserted row by `lastInsertRowid`, and returns it as JSON with 201. A duplicate `isbn` surfaces as a `UNIQUE constraint failed` error caught and mapped to 409. Validation is present on POST and PUT; all persistence is synchronous (better-sqlite3 is synchronous by design). Routes return JSON with endpoint-appropriate status codes (201/200/400/404/409), and unmatched paths fall through to a 404 handler followed by a 500 error handler.
