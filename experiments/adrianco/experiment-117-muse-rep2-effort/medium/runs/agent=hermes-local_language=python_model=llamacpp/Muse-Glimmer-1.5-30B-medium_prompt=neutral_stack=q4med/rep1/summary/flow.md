# Flow

```mermaid
sequenceDiagram
    Client->>app.py: POST /books {title, author, year, isbn}
    app.py->>app.py: validate_book(data)
    app.py->>SQLite: INSERT INTO books ...
    SQLite-->>app.py: lastrowid
    app.py->>SQLite: SELECT * WHERE id=?
    SQLite-->>app.py: row
    app.py-->>Client: 201 {book json}
```

A `POST /books` request parses the JSON body (`request.get_json(silent=True)`, rejecting non-JSON with 400), validates that `title` and `author` are non-empty strings and that `year`/`isbn` are well-typed when present, opens a fresh `sqlite3` connection, inserts the row, re-selects it, and returns it as JSON with 201. Each handler opens and closes its own connection (no pooling). The validation path is shared with `PUT`, which validates against the merged existing+incoming record so partial updates keep required fields valid.
