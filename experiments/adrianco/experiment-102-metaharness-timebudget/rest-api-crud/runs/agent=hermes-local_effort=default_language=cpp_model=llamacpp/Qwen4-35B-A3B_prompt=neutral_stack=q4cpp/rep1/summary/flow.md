# Flow

```mermaid
sequenceDiagram
    Client->>api.cpp: POST /books {title,author,year,isbn}
    api.cpp->>api.cpp: parse_json_object() + parse_book_input(require_core=true)
    alt invalid body / missing title or author
        api.cpp-->>Client: 400 {"error": ...}
    else valid
        api.cpp->>store.cpp: Store::create(title,author,year,isbn)
        store.cpp->>SQLite: INSERT INTO books (prepared stmt, mutex-guarded)
        SQLite-->>store.cpp: last_insert_rowid
        store.cpp-->>api.cpp: Book{id,...}
        api.cpp-->>Client: 201 {Book} + Location: /books/{id}
    end
```

A `POST /books` request is parsed into a JSON object and then into a `BookInput` with `require_core=true`, so title and author must be present, string-typed, and non-empty after trimming — otherwise a `400` with a JSON `error` is returned. On success the handler calls `Store::create`, which runs a mutex-guarded prepared `INSERT` against SQLite and returns the row with its assigned id; the handler responds `201` with the serialized book and a `Location` header. Notable: validation is thorough (type checks, trimming, year range/overflow, lenient numeric-string year and numeric isbn), errors are consistently JSON across all routes including server-generated 404/405, and the store serializes all access with a mutex so the multi-threaded httplib server is safe.
