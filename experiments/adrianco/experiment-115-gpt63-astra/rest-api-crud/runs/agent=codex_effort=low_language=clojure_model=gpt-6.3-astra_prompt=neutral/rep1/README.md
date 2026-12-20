# Book collection API

Install a JDK (17 or newer) and the Clojure CLI. From this directory run
`clojure -M -m books`. The CLI downloads dependencies on first use.
The service listens on port 3000 and creates SQLite file `books.db`.
Set `PORT` and `DB_PATH` to change those defaults. Press Ctrl+C to stop.

Run `clojure -M:test` for the Ring integration tests. Each test uses a fresh
temporary SQLite file.

## Example session

Use the ID returned by POST in place of 1 if the database already has books.

```sh
base=http://localhost:3000
curl "$base/health"
curl -H 'Content-Type: application/json' -d '{"title":"Kindred","author":"Octavia Butler","year":1979,"isbn":"9780807083697"}' "$base/books"
curl "$base/books"
curl "$base/books?author=Octavia%20Butler"
curl "$base/books/1"
curl -X PUT -H 'Content-Type: application/json' -d '{"title":"Kindred","author":"Octavia E. Butler","year":1979}' "$base/books/1"
curl -X DELETE "$base/books/1"
```

POST returns the created book with a generated ID and HTTP 201.
PUT replaces the entire record. Both require nonblank strings for title
and author. Omitted year (integer) and isbn (string) default to null.
GET /books returns an array ordered by ID with optional exact author matching.
DELETE returns the deleted book. Successful reads, replacements and deletions
return HTTP 200. Invalid JSON or fields return 400 and missing records return
404. All responses use JSON.
