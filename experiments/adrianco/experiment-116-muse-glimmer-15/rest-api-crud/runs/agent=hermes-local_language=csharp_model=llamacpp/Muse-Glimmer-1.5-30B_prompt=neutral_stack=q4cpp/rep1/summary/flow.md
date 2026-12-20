# Flow

```mermaid
sequenceDiagram
    Client->>Program.cs: POST /books {title,author,year,isbn}
    Program.cs->>Program.cs: Validate(request)
    Program.cs->>BookRepository: Create(BookInput)
    BookRepository->>SQLite: INSERT INTO books (...)
    SQLite-->>BookRepository: last_insert_rowid()
    BookRepository-->>Program.cs: Book
    Program.cs-->>Client: 201 Created + Location: /books/{id}
```

A `POST /books` request is bound to a `BookRequest`, passed through `Validate` (rejecting missing/whitespace `title` or `author` with a 400 `{error}` body), then persisted by `BookRepository.Create` via a parameterized `INSERT` on a per-call `SqliteConnection`. The repository reads back `last_insert_rowid()` and returns a populated `Book` record, which the handler returns as `201 Created` with a `Location` header. Each repository method opens and disposes its own connection; the repository is registered as a singleton and initializes the schema (`CREATE TABLE IF NOT EXISTS`) in its constructor.
