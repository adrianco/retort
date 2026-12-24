# Flow

```mermaid
sequenceDiagram
    Client->>books_api.py: POST /books {json}
    books_api.py->>books_api.py: route() + _read_json()
    books_api.py->>books_api.py: validate(body)
    books_api.py->>SQLite: INSERT + SELECT row
    SQLite-->>books_api.py: new row
    books_api.py-->>Client: 201 {book json}
```

A `POST /books` request is routed by `BooksApp.route`, the body is read and
JSON-parsed by `_read_json` (enforcing a 1 MB cap and rejecting empty/malformed
bodies with 400), then `validate` normalises fields and raises `HTTPError(422)`
on bad input. On success a per-request SQLite connection (opened via the
`_Closing` context manager that commits/rolls back and closes) inserts the row
and reads it back, returning it as JSON with status 201. Each request opens its
own connection — no pooling, no async — which is appropriate for the stdlib
`wsgiref` single-threaded server used here.
