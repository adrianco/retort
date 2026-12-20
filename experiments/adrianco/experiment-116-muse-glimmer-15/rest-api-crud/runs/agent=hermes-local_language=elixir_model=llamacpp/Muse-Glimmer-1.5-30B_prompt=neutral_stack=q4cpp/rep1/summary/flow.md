# Flow

```mermaid
sequenceDiagram
    Client->>router.ex: POST /books {title,author,year,isbn}
    router.ex->>router.ex: parse_json(conn) (Jason.decode, must be object)
    router.ex->>books.ex: create_book(attrs)
    books.ex->>books.ex: validate_required (title/author non-empty, year int)
    books.ex->>repo.ex: insert(INSERT INTO books ...)
    repo.ex-->>books.ex: {:ok, id}
    books.ex->>repo.ex: get_book(id) -> SELECT
    repo.ex-->>books.ex: row
    books.ex-->>router.ex: {:ok, book}
    router.ex-->>Client: 201 {json book}
```

A `POST /books` reads the request body, requires a JSON object, and validates that
`title` and `author` are non-empty strings (`year` must be an integer if present;
`isbn` an optional string). Validation failure returns `400 {"error": ...}`. On
success the domain layer inserts via a serialized single-connection Exqlite GenServer,
re-reads the inserted row by `last_insert_rowid`, and returns `201` with the created
book as JSON. Notable: persistence is a GenServer-serialized single SQLite connection
(all SQL goes through one process, so writes are naturally serialized); the author
filter uses `LIKE` with `%`/`_`/`\` escaped and `LOWER()` for case-insensitive
substring matching; PUT preserves omitted `year`/`isbn` and clears them on explicit
`null`.
