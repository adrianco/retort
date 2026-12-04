# Flow

```mermaid
sequenceDiagram
    Client->>BookController: POST /books {title,author,year,isbn}
    BookController->>BookController: validate(request)
    BookController->>BookRepository: create(BookRequest)
    BookRepository->>SQLite: INSERT ... RETURN_GENERATED_KEYS
    SQLite-->>BookRepository: generated id
    BookRepository-->>BookController: Book(id,...)
    BookController-->>Client: 201 Created, Location /books/{id}, {json}
```

A `POST /books` request is validated in `BookController.create` (title and author
must be non-blank, else `400 {"error"}`). Valid requests go to
`BookRepository.create`, which inserts via `JdbcTemplate` with a
`GeneratedKeyHolder`, reads back the auto-increment id, and returns a `Book` record.
The controller responds `201 Created` with a `Location` header and the JSON body.
Validation is manual (no Bean Validation annotations); nullable `year`/`isbn` are
handled explicitly in the repository. A `@RestControllerAdvice` maps type-mismatch
and uncaught exceptions to JSON `400`/`500` responses.
