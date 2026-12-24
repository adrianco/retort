# Book Collection API

A REST API in Go (standard library `net/http`) backed by SQLite
([modernc.org/sqlite](https://pkg.go.dev/modernc.org/sqlite), pure Go, no CGO).

## Setup and run

Requires the Go version listed in `go.mod` or newer.

```sh
go mod download
go run .
```

| Variable  | Default    | Purpose              |
|-----------|------------|----------------------|
| `ADDR`    | `:8080`    | Listen address       |
| `DB_PATH` | `books.db` | SQLite database file |

## Test

```sh
go test ./...
```

## Endpoints

| Method | Path          | Success | Errors   |
|--------|---------------|---------|----------|
| GET    | `/health`     | 200     | 503      |
| POST   | `/books`      | 201     | 400, 413 |
| GET    | `/books`      | 200     |          |
| GET    | `/books/{id}` | 200     | 400, 404 |
| PUT    | `/books/{id}` | 200     | 400, 404, 413 |
| DELETE | `/books/{id}` | 204     | 400, 404 |

Errors are returned as `{"error": "message"}`.

- `title` and `author` are required; `year` and `isbn` are optional, and `year`
  must not be negative. ISBN format is not checked.
- `PUT` replaces the whole book, so omitted optional fields are cleared.
- `?author=` matches the full author name, ignoring ASCII case.

```sh
curl -i -X POST localhost:8080/books \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441013593"}'
curl 'localhost:8080/books?author=Frank+Herbert'
curl localhost:8080/books/1
curl -X PUT localhost:8080/books/1 -d '{"title":"Dune Messiah","author":"Frank Herbert","year":1969}'
curl -i -X DELETE localhost:8080/books/1
```
