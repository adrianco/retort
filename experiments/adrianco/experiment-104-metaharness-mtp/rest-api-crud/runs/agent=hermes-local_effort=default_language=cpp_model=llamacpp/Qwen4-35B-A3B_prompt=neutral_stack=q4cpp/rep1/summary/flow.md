# Flow

```mermaid
sequenceDiagram
    Client->>server.cpp: POST /books {title, author, year, isbn}
    server.cpp->>api.cpp: Api::createBook(req, res)
    api.cpp->>api.cpp: parseJsonObject + validate title/author (trim, non-empty)
    api.cpp->>api.cpp: parseYear / parseIsbn (coerce types)
    api.cpp->>store.cpp: Store::create(Book)
    store.cpp->>store.cpp: lock mutex; prepared INSERT; last_insert_rowid()
    store.cpp-->>api.cpp: Book (id assigned)
    api.cpp-->>Client: 201 {json} + Location: /books/{id}
```

A `POST /books` is routed by the httplib server (registered in
`server.cpp:registerRoutes`) to `Api::createBook`. The handler parses the body as a JSON
object, rejecting a missing/empty/non-string `title` or `author` with `400`, and coerces
optional `year` (int or numeric string) and `isbn` (string or number). It then calls
`Store::create`, which takes the store mutex, runs a prepared `INSERT` with per-column
NULL binding for unset `year`/`isbn`, and reads back `sqlite3_last_insert_rowid()`. The
handler responds `201` with the created book as JSON and a `Location` header. On a
`StoreError` it returns `500`.

Deviations / notable points:
- Validation is present and layered: required-field checks, type checks, and type
  coercion for `year`/`isbn`.
- Concurrency is handled by serializing all DB access behind one `std::mutex`; the
  integration suite includes a concurrent-POST test.
- `PUT` is a true partial update: an explicit JSON `null` for `year`/`isbn` clears the
  column, distinguished from an omitted field via `BookUpdate::has_*` flags.
- `405` is handled explicitly for known method/path mismatches because httplib otherwise
  returns `404`.
- No authentication, no pagination, no rate limiting (not required by the task).
