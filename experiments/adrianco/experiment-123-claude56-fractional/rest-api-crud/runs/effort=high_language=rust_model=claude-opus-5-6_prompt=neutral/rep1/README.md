# Books API

A REST service for managing a book collection, written in Rust with
[axum](https://github.com/tokio-rs/axum) and SQLite (via `rusqlite`).

## Setup

You need a recent stable Rust toolchain (edition 2024) and a C compiler. SQLite is compiled in,
so it does not have to be installed.

```sh
cargo run            # start the server on http://127.0.0.1:3000
cargo test           # run the tests
```

| Environment variable | Default          | Purpose                                   |
|----------------------|------------------|-------------------------------------------|
| `BIND_ADDR`          | `127.0.0.1:3000` | Address and port to listen on             |
| `DATABASE_PATH`      | `books.db`       | SQLite file, created on first run         |

## Endpoints

| Method and path      | Success                    | Errors        |
|----------------------|----------------------------|---------------|
| `GET /health`        | `200` `{"status":"ok"}`    | `503`         |
| `POST /books`        | `201`, book + `Location`   | `400`         |
| `GET /books`         | `200`, array of books      |               |
| `GET /books/{id}`    | `200`, book                | `400`, `404`  |
| `PUT /books/{id}`    | `200`, updated book        | `400`, `404`  |
| `DELETE /books/{id}` | `204`, no body             | `400`, `404`  |

```sh
curl -i localhost:3000/books -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441172719"}'
curl 'localhost:3000/books?author=Frank%20Herbert'
curl -X PUT localhost:3000/books/1 -H 'Content-Type: application/json' \
  -d '{"title":"Dune Messiah","author":"Frank Herbert","year":1969}'
curl -i -X DELETE localhost:3000/books/1
```

### Behaviour

- **Fields:** `title` and `author` are required and must not be blank. `year` (an integer from
  -9999 to 9999) and `isbn` (any string) are optional and returned as `null` when absent.
  Surrounding whitespace is trimmed. ISBNs are not checked for format or uniqueness.
- **`PUT` replaces the whole book:** omitting `year` or `isbn` clears it.
- **`?author=`** matches the whole author name, ignoring case for ASCII letters. An empty value
  returns every book.
- **Errors** are JSON: `{"error": "..."}`. Validation failures also list each problem:
  `{"error": "validation failed", "fields": {"title": "title is required"}}`.
  Bodies not sent as `application/json` get `415`.

## Layout

- `src/api.rs`: routes and handlers
- `src/model.rs`: book types and validation
- `src/store.rs`: SQLite access
- `src/error.rs`: error responses
- `tests/api.rs`: integration tests against the router
