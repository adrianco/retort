# Books API

A small Objective-C REST service using Foundation and SQLite. It requires macOS with Xcode Command Line Tools, SQLite.

```sh
make
./books
```

The server listens on all interfaces on port 8080 by default. Set `PORT` to change the port and `BOOKS_DB` to change the SQLite database path (default: `books.sqlite3`). The database and table are created on startup. Run `make test` for integration tests and `make clean` to remove the executable.

```sh
curl -X POST http://localhost:8080/books -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441172719"}'
curl 'http://localhost:8080/books?author=Frank%20Herbert'
```

Endpoints:

- `GET /health`: returns `{"status":"ok"}`.
- `POST /books`: creates a book and returns it with status 201.
- `GET /books`: returns an array ordered by ID. Optional `author` filters by exact, case-sensitive author name.
- `GET /books/{id}`: returns a book.
- `PUT /books/{id}`: replaces a book's fields and returns it.
- `DELETE /books/{id}`: removes a book and returns 204 with an empty body.

Books have an integer `id`, nonempty string `title` and `author`, optional integer `year` from 0 to 9999, and optional string `isbn`. Omitted optional fields are stored as null; PUT requires title and author and resets omitted optional fields to null. Invalid input returns 400, missing resources return 404, unsupported methods return 405, and database errors return 500. Error responses are JSON objects with an `error` field.
