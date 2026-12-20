# Flow

```mermaid
sequenceDiagram
    Client->>api.ts: POST /books {title,author,year,isbn}
    api.ts->>readBook: parse + validate body
    readBook-->>api.ts: [title,author,year,isbn]
    api.ts->>books (SQLite): INSERT ... RETURNING *
    books (SQLite)-->>api.ts: Book row
    api.ts-->>Client: 201 {json} + Location: /books/{id}
```

A `POST /books` request is streamed and size-capped (64 KiB) by `readBook`, which
parses the JSON and enforces non-blank string `title`/`author`, an integer `year`
and a string `isbn` (both optional, defaulting to `null`). The validated tuple is
inserted with a parameterized `INSERT ... RETURNING *`, so the persisted row
(including the generated `id`) is returned directly as the `201` response body with
a `Location` header. All route dispatch happens in a single `createServer` handler
that matches `/books/{id}` with a `\d+` regex; errors are funnelled through one
`try/catch` that maps `InvalidInput` to `400` and anything else to `500`. DB access
is synchronous (`node:sqlite` `DatabaseSync`) inside an async handler.
