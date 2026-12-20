# Flow

```mermaid
sequenceDiagram
    Client->>BookController: POST /books {title,author,year,isbn}
    BookController->>BookRequest: @Valid (NotBlank title/author)
    BookController->>BookRepository: insert(req)
    BookRepository->>SQLite: INSERT ... RETURN_GENERATED_KEYS
    SQLite-->>BookRepository: generated id
    BookRepository-->>BookController: Book
    BookController-->>Client: 201 {json book}
```

A `POST /books` request is bound to a `BookRequest` record and validated by Bean Validation (`@NotBlank` on title and author, `@Min(0)` on year). On success `BookController.create` delegates to `BookRepository.insert`, which runs a parameterized `INSERT` through `JdbcTemplate` against the SQLite file DB and reads back the generated key, returning `201 Created` with the persisted `Book`. Validation failures are caught by `GlobalExceptionHandler` and returned as `400` with a per-field JSON error map; missing ids raise `BookNotFoundException` → `404`. Persistence is real embedded SQLite (schema created on startup from `schema.sql`), not in-memory state.
