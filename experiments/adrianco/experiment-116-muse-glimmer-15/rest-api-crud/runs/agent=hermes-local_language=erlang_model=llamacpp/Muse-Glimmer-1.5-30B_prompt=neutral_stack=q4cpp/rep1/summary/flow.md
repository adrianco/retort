# Flow

```mermaid
sequenceDiagram
    Client->>books_handler: POST /books {json}
    books_handler->>books_handler: read_json_body / json:decode
    books_handler->>books_store: create(Attrs)
    books_store->>books_store: validate(Attrs)
    books_store->>books_store: next_id() (ETS counter)
    books_store->>Mnesia: transaction write(#book{})
    Mnesia-->>books_store: {atomic, ok}
    books_store-->>books_handler: {ok, Book}
    books_handler-->>Client: 201 {json} + Location
```

A `POST /books` request is read fully and JSON-decoded by `books_handler:read_json_body`. The decoded map is passed to `books_store:create/1`, which validates that `title` and `author` are non-empty strings (and that optional `year`/`isbn` have the right types), allocates an id from an ETS counter, and writes a `#book{}` record inside an Mnesia transaction. The persisted record is converted back to a JSON map and returned as `201` with a `Location: /books/{id}` header. Validation failures and malformed JSON short-circuit to `400` with an `{"error": ...}` body; persistence is disk-backed (Mnesia `disc_copies`), so data survives an application restart (exercised by a test).
