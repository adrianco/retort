# Flow

```mermaid
sequenceDiagram
    Client->>app.ts: POST /books {title,author,year,isbn}
    app.ts->>app.ts: requireJson (415 if not application/json)
    app.ts->>app.ts: express.json() parse (400/413 on error)
    app.ts->>validation.ts: validateBook(body)
    validation.ts-->>app.ts: {ok:true, value} | {ok:false, errors}
    app.ts->>repository.ts: books.create(value)
    repository.ts->>repository.ts: INSERT ... RETURNING (SQLite)
    repository.ts-->>app.ts: Book {id,...}
    app.ts-->>Client: 201 + Location: /books/{id} + {json}
```

A `POST /books` first passes a content-type guard (`requireJson`, 415 if not JSON), then Express parses the body (400 on malformed JSON, 413 if oversized). The parsed body is validated and normalised by `validateBook` (title/author required, year an integer in range, strings trimmed and length-capped, unknown fields dropped); a failure returns 400 with field-level `details`. On success the repository performs a parameterised `INSERT ... RETURNING` against SQLite and the handler responds 201 with a `Location` header and the created book as JSON. Reads/updates/deletes follow the same shape, with a shared positive-integer id parser (400 on malformed ids) and 404 for absent books. Error middleware converts 4xx library errors to JSON and masks any 5xx as `{error:"Internal server error"}`. Notable: parameterised SQL throughout (SQL-injection test present), case/diacritic-insensitive author filtering via a stored `author_key`, PUT is a full replace (clears omitted optional fields), and the health check actually probes the DB.
