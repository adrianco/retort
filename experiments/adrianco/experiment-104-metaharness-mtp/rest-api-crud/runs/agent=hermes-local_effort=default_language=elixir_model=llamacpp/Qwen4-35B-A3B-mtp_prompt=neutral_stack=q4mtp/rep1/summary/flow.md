# Flow

```mermaid
sequenceDiagram
    Client->>router.ex: POST /books {title, author, year, isbn}
    router.ex->>router.ex: json_params/1 (read + Jason.decode body)
    router.ex->>books.ex: create_book(params)
    books.ex->>books.ex: validate title/author/year/isbn
    books.ex->>repo.ex: insert_book(attrs) [GenServer.call]
    repo.ex->>repo.ex: prepare/bind/step INSERT, last_insert_rowid
    repo.ex-->>books.ex: {:ok, book}
    books.ex-->>router.ex: {:ok, book}
    router.ex-->>Client: 201 {json book}
```

A request to `POST /books` reads and JSON-decodes the body in the router, then
delegates to `Books.create_book/1`, which validates that `title`/`author` are
present non-blank strings and that `year`/`isbn` have the right types before
handing a normalized attribute map to `Repo.insert_book/1`. The repo is a single
GenServer owning one `Exqlite.Sqlite3` connection, so all SQL is serialized; it
prepares and steps a parameterized INSERT, reads back the row by
`last_insert_rowid`, and returns `{:ok, book}`, which the router renders as a
`201` JSON body. Validation failures short-circuit to `400 {error}` and DB
exceptions are caught by `repo.ex:safe/1` and returned as tagged errors rather
than crashing the GenServer. Notable: parameterized SQL throughout (no
injection), escaped LIKE metacharacters on the author filter, and HTTP is
disabled in the test env so tests drive the router/domain directly.
