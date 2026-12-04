# Flow

```mermaid
sequenceDiagram
    Client->>router.ex: POST /books {title, author, year, isbn}
    router.ex->>router.ex: read_json(conn)
    router.ex->>book.ex: Book.build(params)
    book.ex-->>router.ex: {:ok, book} | {:error, errors}
    router.ex->>store.ex: Store.create(book)
    store.ex->>SQLite: INSERT INTO books ...
    SQLite-->>store.ex: last_insert_rowid
    store.ex-->>router.ex: {:ok, book_with_id}
    router.ex-->>Client: 201 + Location, JSON body
```

A `POST /books` reads and JSON-decodes the body (`read_json/1`; malformed body → 400), validates/casts it with the pure `BookApi.Book.build/1` (title and author required and non-blank, year an optional 0–9999 integer, isbn optional; failures → 422), then calls the `BookApi.Store` GenServer, which binds a prepared `INSERT` on its single SQLite connection and returns the row id. The handler replies 201 with a `Location: /books/{id}` header and the JSON book. The GenServer serializes every create/read/update/delete, so the read-modify-write in `update` is atomic. Validation is pure and separated from persistence; errors are structured per-field.
