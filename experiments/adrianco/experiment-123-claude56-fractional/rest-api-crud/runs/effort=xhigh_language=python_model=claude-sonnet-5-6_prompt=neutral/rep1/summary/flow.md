# Flow

```mermaid
sequenceDiagram
    Client->>app.py: POST /books {title, author, ...}
    app.py->>app.py: read_json(environ)
    app.py->>validation.py: validate_book(payload)
    validation.py-->>app.py: clean book dict
    app.py->>db.py: BookRepository.create(book)
    db.py->>db.py: open connection, INSERT, commit
    db.py-->>app.py: {id, ...book}
    app.py-->>Client: 201 {json} + Location header
```

A `POST /books` request is dispatched by `BookAPI.route` on method + path. The body is read with a `Content-Length` cap (1 MiB → 413) and parsed as JSON (malformed → 400). `validate_book` enforces required non-blank `title`/`author`, optional integer `year` (0–9999) and string `isbn`, trims whitespace, rejects lone surrogates, and aggregates all field errors into a 400. `BookRepository.create` opens its own SQLite connection (committing via context manager) and returns the row with its new id, yielding a 201 plus a `Location` header. Author filtering uses a registered `casefold` SQL function for Unicode-correct, injection-safe, case-insensitive matching. Errors are centralized: `HTTPError`/`ValidationError` map to status codes and any other exception is logged and returned as a JSON 500.
