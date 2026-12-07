# Flow

```mermaid
sequenceDiagram
    Client->>server.cpp: POST /books {title,author,...}
    server.cpp->>json.cpp: Value::parse(body)
    json.cpp-->>server.cpp: Value (or parse error -> 400)
    server.cpp->>server.cpp: parse_book_payload (require title+author -> 400 if missing)
    server.cpp->>store.cpp: BookStore::create(Book)
    store.cpp->>SQLite: INSERT INTO books ...
    SQLite-->>store.cpp: last_insert_rowid
    store.cpp-->>server.cpp: new id
    server.cpp-->>Client: 201 {book json} + Location: /books/{id}
```

A `POST /books` request is read on a per-connection session thread, its body parsed by the self-contained JSON parser (malformed JSON → 400), then validated by `parse_book_payload`, which rejects a missing or blank title/author with 400. A valid payload is inserted through the mutex-protected `BookStore` using a prepared `INSERT`; the generated row id is returned as a 201 with a `Location` header and the serialized book. Reads (`GET /books`, `GET /books/{id}`) follow the same path minus validation, with the optional `?author=` filter applied as a parameterized `WHERE author = ?`. Notable: input validation is present (trimmed non-empty title/author, integer year, string isbn), ids are range/format-checked before the DB query, PUT does a field-wise merge rather than a blind replace, and persistence is real SQLite (survives reopen).
