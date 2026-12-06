# Flow

```mermaid
sequenceDiagram
    Client->>Program.cs: POST /books {title, author, year, isbn}
    Program.cs->>BookInput: Validate()
    BookInput-->>Program.cs: [] (no errors)
    Program.cs->>BookRepository: Create(book)
    BookRepository->>SQLite: INSERT ... ; last_insert_rowid()
    SQLite-->>BookRepository: new Id
    BookRepository-->>Program.cs: Book (with Id)
    Program.cs-->>Client: 201 Created + Location: /books/{id} {json}
```

A `POST /books` request is model-bound to a `BookInput`, validated (title and author required, whitespace-only rejected), then passed to `BookRepository.Create`, which opens a fresh SQLite connection, inserts the row, and reads back the generated id. The response is `201 Created` with a `Location` header and the full book as JSON. The repository opens a connection per operation (no shared/pooled connection object), and the schema is created once on startup via `Initialize()`. Input validation, correct status codes (201/200/400/404/204/503), and parameterized SQL with escaped `LIKE` wildcards are all present.
