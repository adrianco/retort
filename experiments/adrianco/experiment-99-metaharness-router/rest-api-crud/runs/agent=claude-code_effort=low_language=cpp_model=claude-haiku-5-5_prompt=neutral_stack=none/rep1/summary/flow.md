# Flow

```mermaid
sequenceDiagram
    Client->>app.cpp: POST /books {json}
    app.cpp->>app.cpp: read_body() parse JSON (400 if malformed)
    app.cpp->>book.cpp: parse_book(body)
    book.cpp-->>app.cpp: Book (or throws ValidationError -> 400)
    app.cpp->>repository.cpp: repo.create(book)
    repository.cpp->>repository.cpp: INSERT (prepared stmt, mutex)
    repository.cpp-->>app.cpp: Book with id
    app.cpp-->>Client: 201 {json} + Location header
```

A `POST /books` request is parsed as JSON (malformed → 400), validated by `parse_book()` which requires non-empty `title` and `author` and checks optional `year` (0–9999) and `isbn` (ISBN-10/13) — aggregating every error into a `ValidationError` surfaced as `400 {error, details}`. On success the `BookRepository` inserts via a prepared statement under a mutex and returns the row with its assigned id, which the handler serializes to `201` with a `Location` header. All persistence is synchronous SQLite behind a single serializing mutex, so the shared repository is safe across httplib worker threads. Input validation, structured error reporting, and correct status codes are all present.
