# Flow

```mermaid
sequenceDiagram
    Client->>http_server.cpp: POST /books {json}
    http_server.cpp->>http_server.cpp: parse_book_body() validate title/author
    http_server.cpp->>book_store.cpp: store.create(book)
    book_store.cpp->>SQLite: INSERT prepared stmt (mutex-locked)
    SQLite-->>book_store.cpp: last_insert_rowid
    book_store.cpp-->>http_server.cpp: Book{id,...}
    http_server.cpp-->>Client: 201 {json}
```

A `POST /books` is read by a per-connection Beast `Session`, dispatched in `handle()`. The body is parsed and validated by `parse_book_body()` (JSON object with non-empty `title`/`author`; optional integer `year`, string `isbn`; any failure → 400). On success the validated `Book` is passed to `BookStore::create()`, which binds a prepared `INSERT` under a mutex and returns the row with its assigned id, serialized back as JSON with status 201. The server uses one request per connection (`Connection: close`) across a Boost.Asio io_context. Input validation and JSON error bodies are present throughout; no auth, no pagination.
