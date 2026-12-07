# Flow

```mermaid
sequenceDiagram
    Client->>Program.cs: POST /books {title,author,year,isbn}
    Program.cs->>Program.cs: ValidateRequest(request)
    alt invalid (title/author blank or year out of range)
        Program.cs-->>Client: 400 {error}
    else valid
        Program.cs->>BookRepository: InsertAsync(request)
        BookRepository->>SQLite: INSERT INTO Books (...)
        BookRepository->>SQLite: SELECT last_insert_rowid()
        SQLite-->>BookRepository: id
        BookRepository-->>Program.cs: Book
        Program.cs-->>Client: 201 + Location: /books/{id} + Book
    end
```

A `POST /books` request is validated first by `ValidateRequest` (title and author must be non-blank; year, if present, must be 1–2200). On success the handler calls `BookRepository.InsertAsync`, which opens a fresh SQLite connection, runs a parameterised `INSERT`, then reads the assigned id via `last_insert_rowid()` on the same connection (`Microsoft.Data.Sqlite` 11 exposes no `LastInsertedRowId`). The created `Book` is returned with `201 Created` and a relative `Location` header. Input is validated and errors are returned as JSON; persistence is real SQLite rather than in-memory state.
