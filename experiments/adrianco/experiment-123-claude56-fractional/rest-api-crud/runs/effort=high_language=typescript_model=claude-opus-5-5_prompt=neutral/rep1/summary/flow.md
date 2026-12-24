# Flow

```mermaid
sequenceDiagram
    Client->>app.ts: POST /books {title,author,year,isbn}
    app.ts->>validation.ts: validateBookInput(body)
    validation.ts-->>app.ts: {ok:true, value} | {ok:false, errors}
    app.ts->>db.ts: repo.create(value)
    db.ts->>db.ts: INSERT INTO books ... (node:sqlite)
    db.ts-->>app.ts: Book
    app.ts-->>Client: 201 {json} + Location: /books/{id}
```

A `POST /books` request is parsed by `express.json()` (100kb limit), validated by
`validateBookInput` (title/author required and trimmed, year optional integer not in the future,
isbn optional ISBN-10/13 normalised). On success the handler calls `BookRepository.create`, which
inserts a row via Node's built-in `node:sqlite` and returns the persisted `Book`; the handler
responds `201` with a `Location` header. Validation failures return `400` with a per-field
`details` object, duplicate ISBNs surface as `409` via `DuplicateIsbnError`, and malformed JSON is
caught by the error handler as `400`. Persistence is a real embedded SQLite DB (file or
`:memory:`), not in-memory state.
