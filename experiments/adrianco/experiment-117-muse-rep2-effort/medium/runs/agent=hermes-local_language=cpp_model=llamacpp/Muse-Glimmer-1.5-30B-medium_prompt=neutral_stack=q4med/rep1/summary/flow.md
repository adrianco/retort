# Flow

```mermaid
sequenceDiagram
    Client->>server.cpp: POST /books {title,author,year,isbn}
    server.cpp->>server.cpp: parse_json_body + required_string(title,author)
    server.cpp->>store.cpp: Store::create(title,author,year,isbn)
    store.cpp->>SQLite: INSERT INTO books VALUES(?,?,?,?)
    SQLite-->>store.cpp: last_insert_rowid
    store.cpp-->>server.cpp: Book{id,…}
    server.cpp-->>Client: 201 {json} + Location: /books/{id}
```

A `POST /books` request is parsed as a JSON object, then `title` and `author` are validated as required non-empty strings (trimmed; wrong types → 400). Optional `year`/`isbn` are coerced (numeric-string year accepted, numeric isbn stringified). `Store::create` inserts under a mutex-held single SQLite connection and returns the row with its assigned id; the handler responds `201` with the JSON book and a `Location` header. Errors surface as JSON `{error:…}` with 400/404/405/500 status codes. Input validation and error handling are thorough; persistence is synchronous and serialized by a mutex (single connection shared across handler threads).
