# Flow

```mermaid
sequenceDiagram
    Client->>http.c: POST /books {json}
    http.c->>api.c: api_handle_request(method, target, body)
    api.c->>json.c: json_parse(body)
    json.c-->>api.c: json_value_t
    api.c->>api.c: extract_fields() validate title/author
    api.c->>db.c: db_insert(book_input)
    db.c-->>api.c: book_t (id = last_insert_rowid)
    api.c->>json.c: book_to_json()
    api.c-->>http.c: 201 + Location: /books/{id}
    http.c-->>Client: 201 {json}
```

A `POST /books` request is read by the POSIX-socket HTTP layer (`http.c`), which enforces Content-Length / `Expect: 100-continue` / body caps, then hands method, target, and body to the transport-independent router `api.c:api_handle_request`. The router parses the body with the in-tree JSON parser, validates that `title` and `author` are present and non-blank (400 otherwise), inserts via a prepared SQLite statement, and serialises the created record back to JSON with a `201` status and a `Location` header. The routing/validation core is deliberately decoupled from sockets, which is why the unit tests can exercise every endpoint without opening a port. Notable: full input validation and correct status codes are present; persistence is real SQLite (not in-memory); the only external dependency is `libsqlite3`.
