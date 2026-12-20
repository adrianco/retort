# Books REST API

Requires macOS 12 or later and Swift 5.9 or later with the macOS SDK.
Install Xcode Command Line Tools with `xcode-select --install` if needed.
The service uses Apple's Network framework and system SQLite.

Run these commands from the project directory.

```sh
swift build
swift test
swift run Books
```

The server listens on port 8080 on available interfaces. Use on a trusted
network only. There is no authentication or TLS. Stop with Ctrl-C.
Data persists in `books.sqlite` in the working directory. Set `BOOKS_DB`
to a different path or use `BOOKS_DB=:memory: swift run Books` for temporary data.

## Example session

Use the ID returned by POST in place of 1 if the database already has books.

```sh
base=http://localhost:8080
curl "$base/health"
curl -H 'Content-Type: application/json' -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441172719"}' "$base/books"
curl "$base/books"
curl -G --data-urlencode 'author=Frank Herbert' "$base/books"
curl "$base/books/1"
curl -X PUT -H 'Content-Type: application/json' -d '{"title":"Dune Messiah","author":"Frank Herbert","year":1969}' "$base/books/1"
curl -X DELETE "$base/books/1"
```

POST returns 201 with the created book and its integer ID. PUT replaces the
whole book. Both require nonblank strings for title and author. Year is an
optional integer and ISBN an optional string. The author filter matches
exactly, including case. Lists are ordered by ID.

Other successful requests return 200 with JSON. DELETE returns
`{"deleted":true}` and health returns `{"status":"ok"}`. Invalid input returns
400, missing books return 404, and unsupported methods return 405.

The HTTP server handles one request per connection. Send JSON bodies with
Content-Length up to 1 MiB. Chunked requests are unsupported.
