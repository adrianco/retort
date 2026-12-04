# Book Collection API

A REST service for managing a book collection, written in C++17. It uses
[cpp-httplib](https://github.com/yhirose/cpp-httplib) for HTTP, nlohmann/json for JSON,
and SQLite for storage. Dependencies are fetched automatically by CMake.

## Requirements

- CMake 3.16+
- A C++17 compiler (clang++ or g++)
- SQLite3 development headers and library
  - macOS: included with the Xcode command line tools, or `brew install sqlite`
  - Debian/Ubuntu: `sudo apt install libsqlite3-dev`
- Network access on the first configure (to download the HTTP and JSON libraries)

## Build

```sh
cmake -S . -B build
cmake --build build
```

## Run

```sh
./build/book_service
```

Configuration is read from environment variables:

| Variable     | Default       | Meaning                          |
|--------------|---------------|----------------------------------|
| `BOOKS_DB`   | `books.db`    | SQLite database file path        |
| `BOOKS_HOST` | `127.0.0.1`   | Address to bind to               |
| `BOOKS_PORT` | `8080`        | Port to listen on                |

Example:

```sh
BOOKS_PORT=9000 BOOKS_DB=/tmp/books.db ./build/book_service
```

## Test

```sh
cd build && ctest --output-on-failure
# or directly:
./build/book_tests
```

## API

A book has the shape `{"id", "title", "author", "year", "isbn"}`. `title` and `author`
are required non-empty strings. `year` is optional (integer 0–9999). `isbn` is optional
and must be a valid ISBN-10 or ISBN-13 (hyphens and spaces are allowed).

| Method   | Path           | Description                                   | Success        |
|----------|----------------|-----------------------------------------------|----------------|
| `POST`   | `/books`       | Create a book                                 | `201` + body   |
| `GET`    | `/books`       | List books; `?author=` filters by exact name  | `200` + array  |
| `GET`    | `/books/{id}`  | Get one book                                  | `200` + body   |
| `PUT`    | `/books/{id}`  | Replace a book (full update, same validation) | `200` + body   |
| `DELETE` | `/books/{id}`  | Delete a book                                 | `204`          |
| `GET`    | `/health`      | Health check (also verifies the database)     | `200`          |

Errors return JSON `{"error": "..."}`; validation failures also include
`"details": [...]` listing each problem. Status codes: `400` for malformed JSON, invalid
ids or validation errors; `404` for unknown books; `503` from `/health` if the database
is unavailable.

### Examples

```sh
curl -i -X POST localhost:8080/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441172719"}'

curl 'localhost:8080/books?author=Frank%20Herbert'
curl localhost:8080/books/1
curl -X PUT localhost:8080/books/1 -H 'Content-Type: application/json' \
  -d '{"title":"Dune Messiah","author":"Frank Herbert"}'
curl -i -X DELETE localhost:8080/books/1
curl localhost:8080/health
```
