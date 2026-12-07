# Flow

```mermaid
sequenceDiagram
    Client->>app.py: POST /books {title, author, year, isbn}
    app.py->>app.py: validate_book_data(data)
    app.py->>Book: Book(...) + session.add/commit
    Book-->>app.py: persisted row (id assigned)
    app.py-->>Client: 201 {book json}
```

A `POST /books` request parses the JSON body, runs `validate_book_data` (title and author required; year range 0–9999 and ISBN length/format checked when present), constructs a `Book`, and commits it through the SQLAlchemy session, returning `201` with the serialized book. Validation failures return `400` with an `error`/`details` body; a missing/incorrect content type is rejected with `415` by Flask's `get_json()` before the handler body runs. Database errors are caught per-route, rolled back, and surfaced as `500`.
