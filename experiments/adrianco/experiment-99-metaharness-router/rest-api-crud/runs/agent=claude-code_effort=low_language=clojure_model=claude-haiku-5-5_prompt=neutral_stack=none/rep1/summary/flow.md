# Flow

```mermaid
sequenceDiagram
    Client->>app.clj: POST /books {title,author,year,isbn}
    app.clj->>app.clj: parse-body (JSON → map)
    app.clj->>validation.clj: validate-book
    validation.clj-->>app.clj: {:ok book} | {:errors [...]}
    app.clj->>db.clj: create-book! ds book
    db.clj->>SQLite: INSERT ... RETURNING *
    SQLite-->>db.clj: row
    db.clj-->>app.clj: book row
    app.clj-->>Client: 201 {json book}
```

A `POST /books` request has its body slurped and parsed as a JSON object
(`parse-body`); a blank or non-object body yields `400`. The parsed map is run
through `validation/validate-book`, which requires non-blank `title` and
`author` and type-checks optional `year` (integer) and `isbn` (string); failures
return `400` with a `:details` list. On success the normalised (trimmed) book is
inserted via `db/create-book!` using a parameterised `INSERT ... RETURNING *`
against SQLite, and the stored row is returned as `201` JSON. Each test gets its
own temp SQLite file. Notable: case-insensitive author filtering (`lower()`),
parameterised SQL throughout (no injection), id-must-be-integer guard returning
`400`, and a `/health` endpoint that pings the DB and degrades to `503`.
