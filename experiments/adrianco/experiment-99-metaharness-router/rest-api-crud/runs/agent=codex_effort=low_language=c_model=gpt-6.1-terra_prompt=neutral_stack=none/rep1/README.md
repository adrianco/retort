# Books API

A small C HTTP service backed by SQLite. Requires a C11 compiler, SQLite 3.38 or later (including JSON functions), SQLite development headers.

```sh
make
./books-server
make test
```

The server listens on port 8080 by default. Set `PORT` to change it and `BOOKS_DB` to select the database file (default `books.db`). The database and table are created on startup.

All responses are JSON. `POST /books` creates a book and returns 201; `GET /books` lists books and accepts an exact, case-sensitive `author` query parameter; `GET /books/{id}` retrieves one; `PUT /books/{id}` replaces its fields; and `DELETE /books/{id}` deletes it. `GET /health` returns the service status. Missing books return 404. For POST and PUT, provide a JSON object with nonblank string `title` and `author`; optional `year` is an integer or null and `isbn` is a string or null. Omitted optional fields become null. Invalid input returns 400.

```sh
curl -X POST http://localhost:8080/books -H 'Content-Type: application/json' \
  -d '{"title":"Kindred","author":"Octavia Butler","year":1979,"isbn":"9780807083697"}'
curl 'http://localhost:8080/books?author=Octavia%20Butler'
```
