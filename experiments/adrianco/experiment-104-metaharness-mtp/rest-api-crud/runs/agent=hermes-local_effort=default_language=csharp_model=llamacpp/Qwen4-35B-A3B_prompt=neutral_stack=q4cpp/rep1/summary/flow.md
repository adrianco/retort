# Flow

```mermaid
sequenceDiagram
    Client->>Program.cs: POST /books {title,author,year,isbn}
    Program.cs->>Program.cs: ValidateBookInput(input)
    Program.cs->>BookRepository: Create(input)
    BookRepository->>SQLite: INSERT INTO Books (...)
    BookRepository->>SQLite: SELECT last_insert_rowid()
    SQLite-->>BookRepository: id
    BookRepository-->>Program.cs: Book
    Program.cs-->>Client: 201 Created + Location /books/{id}
```

A `POST /books` request is first validated (`title` and `author` must be
non-whitespace, else `400`). The handler calls `BookRepository.Create`, which
opens a short-lived SQLite connection, inserts with parameterised SQL, reads
`last_insert_rowid()` on the same connection, and returns the persisted `Book`.
The handler responds `201 Created` with a `Location` header. Each repository
operation opens and closes its own connection; validation is explicit (not
DataAnnotations), and the schema is created once at startup via `Initialize()`.
