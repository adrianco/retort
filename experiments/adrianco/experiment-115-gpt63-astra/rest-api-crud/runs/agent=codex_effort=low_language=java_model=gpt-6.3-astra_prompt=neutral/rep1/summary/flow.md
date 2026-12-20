# Flow

```mermaid
sequenceDiagram
    Client->>Books.java: POST /books {title,author,year,isbn}
    Books.java->>Books.java: @Valid Input (@NotBlank title/author)
    Books.java->>H2: INSERT ... SELECT id FROM FINAL TABLE
    H2-->>Books.java: generated id
    Books.java-->>Client: 201 Created + Location + {book json}
```

A `POST /books` request is bound to the `Input` record and validated by Jakarta Bean Validation (`@NotBlank` on title and author); a validation failure is caught by the `MethodArgumentNotValidException` handler and returned as 400. On success the handler issues an H2 `INSERT ... SELECT id FROM FINAL TABLE` through `JdbcClient` to persist the row and retrieve the generated identity in one statement, then returns 201 with a `Location` header and the created book as JSON. Persistence is a file-backed H2 database (`jdbc:h2:file:./books`), so data survives restarts; tests override the datasource URL to in-memory H2 and run inside a rolled-back `@Transactional` boundary.
