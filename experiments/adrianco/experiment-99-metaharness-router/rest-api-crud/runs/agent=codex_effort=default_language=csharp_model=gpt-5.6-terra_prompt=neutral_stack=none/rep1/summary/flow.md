# Flow

```mermaid
sequenceDiagram
    Client->>Program.cs: POST /books {title, author, year, isbn}
    Program.cs->>Program.cs: Validate(request)
    alt title/author missing
        Program.cs-->>Client: 400 ValidationProblem
    else valid
        Program.cs->>BookDbContext: Books.Add(book)
        BookDbContext->>SQLite: SaveChangesAsync()
        SQLite-->>BookDbContext: Id assigned
        Program.cs-->>Client: 201 Created /books/{id} {json}
    end
```

A `POST /books` request is model-bound to `BookRequest`, then `Validate()` rejects blank/whitespace `title` or `author` with a `400 ValidationProblem`. On success the DTO is mapped to a `Book` entity (trimming strings, nulling blank optionals), added to the EF Core `BookDbContext`, and persisted to the SQLite `books.db` via `SaveChangesAsync()`; the handler returns `201 Created` with a `Location` header and the JSON body. All handlers are `async`, reads use `AsNoTracking()`, and the schema is created once at startup via `Database.EnsureCreated()` (no migrations). Error handling is limited to validation and not-found cases; there is no handling for malformed JSON beyond the framework default or for DB-level failures.
