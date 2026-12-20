# Flow

```mermaid
sequenceDiagram
    Client->>app.py: POST /books {title, author, year, isbn}
    app.py->>app.py: _read_json_body()
    app.py->>app.py: validate_book(data)
    app.py->>BookStore: create(**clean)
    BookStore->>sqlite3: INSERT INTO books ...
    BookStore->>sqlite3: SELECT ... WHERE id=lastrowid
    sqlite3-->>BookStore: row
    BookStore-->>app.py: book dict
    app.py-->>Client: 201 {json book}
```

A `POST /books` reads the Content-Length-bounded JSON body, runs `validate_book` (title/author required and non-blank; `year` must be an int in 0–2100, with `bool` rejected explicitly; `isbn` must be a non-empty string if present), then inserts via the thread-safe `BookStore` and returns the persisted row with its new `id` as `201`. Malformed JSON or validation failures return `400 {"error": ...}` before any DB write. Concurrency is handled with a re-entrant lock because `create()`/`update()` call `get()` while holding it.
