# Flow

```mermaid
sequenceDiagram
    Client->>http_server.c: POST /books {json}
    http_server.c->>book_api.c: book_api_dispatch(db, req, res)
    book_api.c->>json.c: json_parse(body)
    json.c-->>book_api.c: json_value
    book_api.c->>book_api.c: book_api_validate (title/author required)
    book_api.c->>store.c: store_create(...) INSERT
    store.c-->>book_api.c: new id
    book_api.c->>store.c: store_get(id)
    store.c-->>book_api.c: canonical row
    book_api.c-->>http_server.c: 201 {"book":{...}} + Location
    http_server.c-->>Client: HTTP/1.1 201
```

A `POST /books` is accepted by the thread-per-connection HTTP server, which hands the parsed request to `book_api_dispatch`. The handler parses the body with the hand-rolled JSON parser, rejects malformed JSON or missing/blank `title`/`author` with `400`, inserts via a prepared statement into the SQLite `books` table, then re-reads the stored row and returns it as `201` with a `Location` header. Reads (`GET /books`, `GET /books/{id}`) follow the same dispatch → store → JSON-serialize path; the list route optionally applies a case-insensitive `?author=` filter in SQL. Persistence is real SQLite (WAL, serialized mode), verified by a restart test. Error handling is thorough: DB errors surface as `500`, unknown ids as `404`, wrong methods as `405` with `Allow`.
