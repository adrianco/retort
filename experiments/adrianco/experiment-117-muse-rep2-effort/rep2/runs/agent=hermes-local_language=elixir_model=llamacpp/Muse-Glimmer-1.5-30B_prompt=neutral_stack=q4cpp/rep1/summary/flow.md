# Flow

```mermaid
sequenceDiagram
    Client->>Router: POST /books {json}
    Router->>Router: parse_body (Jason.decode, is_map)
    Router->>Books: create(attrs)
    Books->>Books: required_string(title/author), optional year/isbn
    Books->>Repo: insert(title, author, year, isbn)
    Repo->>Repo: GenServer.call -> Sqlite3 prepare/bind/step
    Repo-->>Books: {:ok, id}
    Books-->>Router: {:ok, book}
    Router-->>Client: 201 {json book}
```

A `POST /books` request has its body read and JSON-decoded by `router.ex:parse_body`; invalid JSON short-circuits to `400`. The decoded map goes to `Books.create/1`, which validates that `title` and `author` are non-blank strings and that `year`/`isbn` have the right types, returning `{:error, {:validation, msg}}` → `400` on failure. On success it calls `Repo.insert/4`, which serializes the SQL through the single-connection GenServer (prepare → bind → step → `last_insert_rowid`), and the router returns `201` with the created book as JSON. Notable: persistence is a real SQLite file via Exqlite; all DB access is serialized through one GenServer process (deliberate, documented); the author filter uses a case-insensitive `LIKE` with proper `ESCAPE` handling; validation and error handling are thorough.
