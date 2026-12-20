# Flow

```mermaid
sequenceDiagram
    Client->>main.go: POST /books {title,author,year,isbn}
    main.go->>main.go: decodeBody (DisallowUnknownFields + require title/author)
    alt invalid payload
        main.go-->>Client: 400 {"error": ...}
    else valid
        main.go->>Store: Create(bookInput)
        Store->>SQLite: INSERT INTO books ...
        SQLite-->>Store: LastInsertId
        Store-->>main.go: Book{ID,...}
        main.go-->>Client: 201 {json Book}
    end
```

The representative flow is `POST /books`: the handler decodes the JSON body with `DisallowUnknownFields()`, rejects missing/blank `title` or `author` with a `400`, otherwise inserts a row via `Store.Create` and returns the created `Book` (with its assigned `id`) as `201`. The store sets `SetMaxOpenConns(1)` so SQLite writes are serialized. Error handling is present throughout (400 for bad input/ids, 404 for absent records, 500 for DB errors); there is no pagination and no auth, neither of which the spec requires.
