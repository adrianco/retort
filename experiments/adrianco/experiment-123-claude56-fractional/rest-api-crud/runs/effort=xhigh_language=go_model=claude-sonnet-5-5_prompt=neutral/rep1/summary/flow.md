# Flow

```mermaid
sequenceDiagram
    Client->>handlers.go: POST /books {title,author,year,isbn}
    handlers.go->>handlers.go: decodeBookInput (MaxBytesReader, strict decode)
    handlers.go->>book.go: Normalize + Validate
    book.go-->>handlers.go: problems (empty if valid)
    handlers.go->>store.go: Create(ctx, BookInput)
    store.go->>store.go: INSERT ... RETURNING
    store.go-->>handlers.go: Book (with id, timestamps)
    handlers.go-->>Client: 201 Created + Location + {json}
```

A `POST /books` request is wrapped by recover + request-logging middleware, then
decoded with a 1 MiB body cap and a strict JSON decoder that rejects trailing
documents and type mismatches. The input is trimmed (`Normalize`) and checked
(`Validate`) — missing/blank title or author, out-of-range year, or over-length
fields yield a `400` with a per-field `details` map and no row is written. Valid
input is inserted via an `INSERT ... RETURNING` against SQLite and the created
book (with generated id and RFC3339Nano timestamps) is returned as `201` with a
`Location` header. Notable: standard-library `net/http` method+path routing (no
framework), pure-Go SQLite driver (no cgo), single-connection pool for writer
serialization, validation aggregates all problems rather than failing on the first.
