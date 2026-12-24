# Flow

```mermaid
sequenceDiagram
    Client->>main.py: POST /books {title, author, year, isbn}
    main.py->>schemas.py: validate BookIn
    schemas.py-->>main.py: BookIn (or 422)
    main.py->>repository.py: repo.create(data)
    repository.py->>SQLite: INSERT INTO books ...
    SQLite-->>repository.py: lastrowid
    repository.py-->>main.py: Book
    main.py-->>Client: 201 {json}, Location: /books/{id}
```

A `POST /books` request is validated by Pydantic (`BookIn`); on failure the
custom handler returns 422 with a JSON-safe `detail` list. On success,
`BookRepository.create` opens a fresh SQLite connection (one connection per
operation, committed via a `with conn:` transaction), inserts the row, and
returns a `Book` built from `lastrowid`. The handler sets a `Location` header
and returns 201. Reads/updates/deletes follow the same connection-per-op
pattern; the author filter uses a registered `casefold` SQLite function with
`instr(...)` for case-insensitive, Unicode-aware substring matching that treats
`%` and SQL metacharacters as literals.
