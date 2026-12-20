# Book collection API

Install current stable Rust with Cargo and a C compiler for bundled SQLite.
From this directory, run

```sh
cargo build --locked
cargo test --locked
cargo run --locked
```

The Axum server listens on http://127.0.0.1:3000 and creates
`books.sqlite3` in the working directory. Tests use separate in-memory databases.

## Try it

In another terminal, run these commands against a fresh database.
For an existing collection, replace 1 with the ID returned by POST.

```sh
base=http://127.0.0.1:3000
curl "$base/health"
curl -H 'Content-Type: application/json' -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441172719"}' "$base/books"
curl "$base/books"
curl "$base/books?author=Frank%20Herbert"
curl "$base/books/1"
curl -X PUT -H 'Content-Type: application/json' -d '{"title":"Dune","author":"Frank Herbert","year":1965}' "$base/books/1"
curl -X DELETE "$base/books/1"
```

POST creates a book and returns it with a generated integer ID and HTTP 201.
PUT replaces all fields. Both require nonblank title and author strings,
which are trimmed before storage. Missing or null year (integer) and isbn
(string) are stored as null. The example PUT clears the ISBN.

GET /books returns an array ordered by ID. The optional author filter matches
the full stored name exactly, including case. DELETE returns the deleted ID
as `{"deleted":1}`. GET /health returns `{"status":"ok"}`. Successful reads,
updates and deletes return HTTP 200.

Errors include an `error` message. Invalid IDs and malformed JSON return 400,
missing books return 404, unsupported request content types return 415,
and invalid book fields return 422.
