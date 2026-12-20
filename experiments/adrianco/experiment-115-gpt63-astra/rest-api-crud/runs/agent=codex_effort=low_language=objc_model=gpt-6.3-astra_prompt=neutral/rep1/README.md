# Book collection API

Use macOS 13 or newer with Xcode Command Line Tools (`xcode-select --install`).
The Objective-C service uses Foundation, CFNetwork and SQLite supplied by macOS.

```sh
make
./books
```

The server listens on 127.0.0.1 port 8080 and creates books.sqlite3 in the
working directory. Override both with `./books 9000 collection.db`.
Stop with Ctrl-C. This single-threaded local service handles one request per
connection, with a 1 MiB total request limit. Send JSON with Content-Length.
Chunked requests are unsupported.

```sh
curl http://127.0.0.1:8080/health
curl -H 'Content-Type: application/json' -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"001"}' http://127.0.0.1:8080/books
curl 'http://127.0.0.1:8080/books?author=Frank%20Herbert'
```

| Method and path | JSON response |
| --- | --- |
| GET /health | 200 with status ok |
| POST /books | 201 with created book and generated integer id |
| GET /books | 200 with array ordered by id, optionally filtered by exact author |
| GET /books/{id} | 200 with book |
| PUT /books/{id} | 200 with replacement book |
| DELETE /books/{id} | 200 with deleted book |

POST and PUT require nonblank strings for title and author. Optional year
is a signed 32-bit integer and isbn is a string. Omitted optional fields
become null, including on replacement. Errors return a JSON error field
with 400 for invalid input, 404 for missing resources or 405 for unsupported methods.

Run `make test` with Python 3. The integration tests use temporary databases
and connected Unix socket pairs. Each request starts a fresh service process
with `--socket-stdin`, exercising HTTP and persistence without opening a TCP port.
