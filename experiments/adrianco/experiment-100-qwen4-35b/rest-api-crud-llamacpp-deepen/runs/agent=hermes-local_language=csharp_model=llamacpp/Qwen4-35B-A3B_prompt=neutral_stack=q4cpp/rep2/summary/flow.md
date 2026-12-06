# Flow

```mermaid
sequenceDiagram
    Client->>Program.cs: POST /books {title,author,year,isbn}
    Program.cs->>Program.cs: Validate(request)
    Program.cs->>BookRepository: Create(title,author,year,isbn)
    BookRepository->>SQLite: INSERT ... ; SELECT last_insert_rowid()
    SQLite-->>BookRepository: new id
    BookRepository-->>Program.cs: Book
    Program.cs-->>Client: 201 Created + Location + {Book}
```

A request to `POST /books` is validated in `Program.cs:Validate` (title and author must be non-whitespace, else `400 {error}`), then handed to `BookRepository.Create`, which opens its own SQLite connection, runs a parameterised `INSERT` and reads back `last_insert_rowid()`, returning a `Book` record. The handler responds `201 Created` with a `Location: /books/{id}` header and the serialized book. Each repository operation opens and disposes its own connection; the schema is created on first use via `CREATE TABLE IF NOT EXISTS`. Input validation and 404/400 error handling are present throughout; PUT is a full replacement (omitted optional fields are cleared), documented in the README.
