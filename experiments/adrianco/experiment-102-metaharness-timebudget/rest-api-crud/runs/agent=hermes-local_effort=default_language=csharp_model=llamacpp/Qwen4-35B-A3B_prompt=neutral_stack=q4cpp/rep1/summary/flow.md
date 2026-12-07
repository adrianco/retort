# Flow

```mermaid
sequenceDiagram
    Client->>Program.cs: POST /books {title, author, year, isbn}
    Program.cs->>Program.cs: ValidateBookInput(input)
    Program.cs->>BookRepository: CreateAsync(input)
    BookRepository->>SQLite: INSERT INTO Books (...)
    BookRepository->>SQLite: SELECT last_insert_rowid()
    SQLite-->>BookRepository: id
    BookRepository-->>Program.cs: Book
    Program.cs-->>Client: 201 Created + Location /books/{id}
```

A `POST /books` request is validated (`title` and `author` required, else `400 {error}`), then handed to `BookRepository.CreateAsync`, which opens a per-operation SQLite connection, inserts the row, reads back the autoincrement id via `last_insert_rowid()` on the same connection, and returns the persisted `Book`. The handler responds `201` with a `Location` header. A new connection is opened and closed per operation; all SQL is parameterised. Schema is created at startup via `InitializeAsync`. The repository is registered as a singleton through a factory delegate so the DB path is read from `IConfiguration` after host build, which lets integration tests inject a throwaway DB path.
