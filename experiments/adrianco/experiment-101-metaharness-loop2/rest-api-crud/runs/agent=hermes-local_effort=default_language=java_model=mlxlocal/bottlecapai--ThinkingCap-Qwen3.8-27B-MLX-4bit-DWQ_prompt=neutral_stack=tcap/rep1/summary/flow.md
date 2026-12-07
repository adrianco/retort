# Flow

```mermaid
sequenceDiagram
    Client->>BookController: POST /books {title,author,year,isbn}
    BookController->>BookService: create(request)
    BookService->>BookService: validate(request)
    BookService->>JdbcBookRepository: insert(book)
    JdbcBookRepository->>SQLite: INSERT INTO books ...
    SQLite-->>JdbcBookRepository: generated id
    JdbcBookRepository-->>BookService: Book(id, ...)
    BookService-->>BookController: Book
    BookController-->>Client: 201 Created + Location + {json}
```

A `POST /books` request is bound to a `BookRequest` record, passed to `BookService.create`, which validates that `title` and `author` are non-blank (throwing `ValidationException` → 400 otherwise), trims fields, and delegates to `JdbcBookRepository.insert`. The repository runs a parameterized `INSERT` against SQLite via `JdbcTemplate`, retrieves the generated key, and returns the persisted `Book`. The controller responds `201 Created` with a `Location` header and the JSON body. Validation and not-found cases are centralized in `GlobalExceptionHandler`, which emits structured `{"error": ...}` JSON with correct status codes. Persistence is real SQLite (file `books.db`), not in-memory state.
