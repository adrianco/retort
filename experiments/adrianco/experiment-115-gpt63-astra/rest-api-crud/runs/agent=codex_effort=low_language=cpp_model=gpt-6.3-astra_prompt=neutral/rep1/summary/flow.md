# Flow

```mermaid
sequenceDiagram
    Client->>main.cpp: POST /books {json}
    main.cpp->>main.cpp: serve() read request
    main.cpp->>api.hpp: route(db, req) under global mutex
    api.hpp->>api.hpp: validate title/author/year/isbn
    api.hpp->>SQLite: INSERT INTO books(...)
    SQLite-->>api.hpp: last_insert_rowid
    api.hpp->>SQLite: SELECT * WHERE id=?
    SQLite-->>api.hpp: row
    api.hpp-->>main.cpp: {201, Book json}
    main.cpp-->>Client: 201 application/json
```

A connection is accepted on the listener and posted to an 8-thread `boost::asio::thread_pool`. `serve()` reads one HTTP request and calls `route()`. All routing is serialized behind a single `static std::mutex`, so the SQLite connection is effectively accessed one request at a time (coarse-grained; no connection pool). `route()` parses the JSON body, rejects blank `title`/`author` and wrong-typed `year`/`isbn` with `400`, inserts the row, then re-selects it to return the canonical representation with `201`. Connections are `keep_alive(false)` — one request per socket. Errors map to `400`/`404`/`405`/`500` JSON bodies; no authentication (noted in the README).
