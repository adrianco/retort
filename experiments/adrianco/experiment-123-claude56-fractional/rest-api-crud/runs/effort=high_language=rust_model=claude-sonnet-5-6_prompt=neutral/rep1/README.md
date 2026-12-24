# book-api

A REST API for managing a book collection, written in Rust with
[axum](https://github.com/tokio-rs/axum) and SQLite
([rusqlite](https://github.com/rusqlite/rusqlite)).

## Setup

You need Rust 1.89 or later and a C compiler. SQLite is compiled into the
binary, so there is nothing else to install.

```sh
cargo build --release
```

## Run

```sh
cargo run --release
```

The server listens on `http://127.0.0.1:3000` and creates `books.db` in the
current directory. Both can be changed with environment variables:

| Variable        | Default          | Meaning              |
|-----------------|------------------|----------------------|
| `BIND_ADDR`     | `127.0.0.1:3000` | Address to listen on |
| `DATABASE_PATH` | `books.db`       | SQLite database file |

```sh
BIND_ADDR=0.0.0.0:8080 DATABASE_PATH=/tmp/library.db cargo run --release
```

There is no authentication, so think before binding to a public address.

## Test

```sh
cargo test
```

## API

| Method | Path          | Success          | Errors        |
|--------|---------------|------------------|---------------|
| GET    | `/health`     | 200              | 503           |
| POST   | `/books`      | 201 + `Location` | 400, 413, 415 |
| GET    | `/books`      | 200              | 400           |
| GET    | `/books/{id}` | 200              | 400, 404      |
| PUT    | `/books/{id}` | 200              | 400, 404, 413, 415 |
| DELETE | `/books/{id}` | 204 (no body)    | 400, 404      |

Database failures return 500. All errors have the shape `{"error": "message"}`.

### Book fields

| Field    | Type    | Required               |
|----------|---------|------------------------|
| `title`  | string  | yes, not blank         |
| `author` | string  | yes, not blank         |
| `year`   | integer | no                     |
| `isbn`   | string  | no (format not checked) |

- The server assigns `id`; an `id` in a request body is ignored, as are other
  unknown fields.
- Surrounding whitespace is trimmed from text fields.
- `PUT` replaces the whole book, so omitted optional fields become `null`.
- `?author=` matches the whole author name, ignoring case for ASCII letters only.
- The list is ordered by `id` and is not paginated.

### Examples

```sh
curl -i -X POST http://127.0.0.1:3000/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441172719"}'

curl http://127.0.0.1:3000/books
curl 'http://127.0.0.1:3000/books?author=Frank%20Herbert'
curl http://127.0.0.1:3000/books/1

curl -X PUT http://127.0.0.1:3000/books/1 \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune Messiah","author":"Frank Herbert","year":1969}'

curl -i -X DELETE http://127.0.0.1:3000/books/1
curl http://127.0.0.1:3000/health
```
