# Flow

```mermaid
sequenceDiagram
    Client->>BookApiServer: POST /books {title, author, year, isbn}
    BookApiServer->>BookApiServer: parseBookInput() (validate title/author non-blank)
    BookApiServer->>BookStore: create(title, author, year, isbn)
    BookStore->>SQLite: INSERT ... RETURN_GENERATED_KEYS
    SQLite-->>BookStore: generated id
    BookStore-->>BookApiServer: Book
    BookApiServer-->>Client: 201 {json Book} + Location header
```

A `POST /books` request is read from the body and parsed by `parseBookInput()`, which rejects blank/missing `title` or `author`, non-object bodies, invalid JSON, and non-integer `year` with `400`. On success the handler calls `BookStore.create()`, which runs a parameterized `INSERT` against the SQLite file and returns the row with its generated id; the server responds `201` with the JSON book and a `Location` header. Persistence is real on-disk SQLite via Xerial JDBC (not in-memory); all store methods are `synchronized` for safety under the server's cached thread pool. The `?author=` filter escapes LIKE wildcards and matches case-insensitively.
