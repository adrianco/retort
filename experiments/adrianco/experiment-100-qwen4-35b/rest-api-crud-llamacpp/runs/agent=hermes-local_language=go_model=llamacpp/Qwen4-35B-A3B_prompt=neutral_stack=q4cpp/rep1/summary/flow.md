# Flow

```mermaid
sequenceDiagram
    Client->>server.go: POST /books {json}
    server.go->>server.go: decodeBookInput + validate (title/author required)
    server.go->>store.go: Store.Create(Book)
    store.go->>SQLite: INSERT INTO books ...
    SQLite-->>store.go: LastInsertId
    store.go-->>server.go: Book{ID,...}
    server.go-->>Client: 201 Created + Location + {json}
```

A `POST /books` request is decoded into a `bookInput`, which is validated
(`title` and `author` must be non-empty after trimming; a decode error or empty
field yields `400`). The validated input is converted to a `Book` and persisted
via `Store.Create`, which runs a parameterized `INSERT` against SQLite and
returns the row's assigned ID. The handler sets a `Location` header and writes
`201` with the created book as JSON. Error handling is consistent throughout:
store lookups return a sentinel `ErrBookNotFound` mapped to `404`, invalid ids
to `400`, and unexpected DB errors are logged and surfaced as `500`. Persistence
is real SQLite (pure-Go `modernc.org/sqlite`), not in-memory state.
