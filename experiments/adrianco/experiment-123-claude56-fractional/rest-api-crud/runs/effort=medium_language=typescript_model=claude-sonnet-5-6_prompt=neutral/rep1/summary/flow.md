# Flow

```mermaid
sequenceDiagram
    Client->>app.ts: POST /books {title, author, year, isbn}
    app.ts->>validation.ts: validateBook(req.body)
    validation.ts-->>app.ts: {ok:true, value} | {ok:false, errors}
    app.ts->>db.ts: store.create(value)
    db.ts->>SQLite: INSERT ... ; SELECT row
    SQLite-->>db.ts: Book row
    db.ts-->>app.ts: Book
    app.ts-->>Client: 201 + Location: /books/:id {json}
```

A `POST /books` request is parsed by `express.json()`, validated by `validateBook`
(title and author must be non-empty strings; `year` must be an integer if present;
`isbn` must be a string if present). On failure it returns `400 {errors}`. On success
`store.create` inserts the row and re-selects it, and the handler responds `201` with a
`Location` header. IDs are validated against `^[1-9]\d*$` before any store lookup, so
non-numeric, zero, negative and fractional IDs fall through to `404`. `PUT` is a full
replace: omitted optional fields become `null`. Persistence is synchronous via Node's
built-in `node:sqlite`; tests run against an in-memory (`:memory:`) database on a live
ephemeral-port server.
