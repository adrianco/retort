# Flow

```mermaid
sequenceDiagram
    Client->>Router: POST /books {json}
    Router->>Router: parse_body (read_body + Jason.decode)
    Router->>Books: create(attrs)
    Books->>Books: validate (title/author required, year int, isbn string)
    Books->>Repo: insert(fields)
    Repo->>Repo: GenServer.call -> Sqlite3 prepare/bind/step
    Repo-->>Books: {:ok, %{id, title, author, year, isbn}}
    Books-->>Router: {:ok, book}
    Router-->>Client: 201 {json}
```

A `POST /books` request has its body read and JSON-decoded by `router.ex:parse_body`. The decoded map goes to `Books.create/2`, which validates that `title` and `author` are present non-blank strings (and that `year` is an integer and `isbn` a string when supplied) before delegating to `Repo.insert/2`. The Repo is a GenServer wrapping a single SQLite connection, so every statement is serialized through one process — this makes `last_insert_rowid` safe under concurrency. The inserted row is returned and rendered as JSON with a 201. Validation failures short-circuit to a 400 with a per-field error map; malformed JSON returns a 400 before reaching Books. Notable: all persistence is real SQLite (not in-memory), LIKE metacharacters are escaped in the author filter, and the test config disables the HTTP listener so router/unit tests run without a port.
