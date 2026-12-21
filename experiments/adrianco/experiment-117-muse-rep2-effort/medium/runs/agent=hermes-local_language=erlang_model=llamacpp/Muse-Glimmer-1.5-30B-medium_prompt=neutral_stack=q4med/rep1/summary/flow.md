# Flow

```mermaid
sequenceDiagram
    Client->>books_handler: POST /books {json}
    books_handler->>books_handler: read_all_body + parse_and_validate
    books_handler->>books_store: create(Params)
    books_store->>books_store: ets:update_counter(next_id)
    books_store->>Mnesia: transaction(write Rec)
    Mnesia-->>books_store: {atomic, ok}
    books_store-->>books_handler: {ok, BookMap}
    books_handler-->>Client: 201 {json}
```

A `POST /books` is handled by the single `books_handler:init/2`, which dispatches on method and path. It reads the full body, JSON-decodes it, and validates that `title` and `author` are non-empty binaries (and that `year`/`isbn`, if present, have the right types) — rejecting with `400` otherwise. On success it calls `books_store:create/1`, which allocates an id from an ETS counter and writes the record inside a Mnesia transaction, then returns the created book as JSON with `201`. All store access is serialised through one gen_server, so writes are race-free; validation and error handling are present throughout.
