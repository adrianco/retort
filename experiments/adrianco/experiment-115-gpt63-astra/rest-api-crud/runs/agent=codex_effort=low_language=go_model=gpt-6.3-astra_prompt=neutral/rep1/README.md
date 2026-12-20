# Book collection API

Install Go 1.22 or newer and a C compiler for the SQLite driver. Enable CGO if disabled. From this directory run

```sh
go mod download
go test ./...
go build .
go run .
```

The service listens on port 8080 and creates `books.db` in the working directory. Stop it with Ctrl+C. Tests use isolated databases.

```sh
curl -i http://localhost:8080/books -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441172719"}'
curl 'http://localhost:8080/books?author=Frank%20Herbert'
```

| Request | Success |
| --- | --- |
| GET /health | 200 with database status |
| POST /books | 201 with the created book and a Location header |
| GET /books | 200 with an array ordered by ID. Optional author filter matches exactly |
| GET /books/{id} | 200 with the book |
| PUT /books/{id} | 200 with the full replacement |
| DELETE /books/{id} | 200 with the deleted ID in the deleted field |

POST and PUT require nonblank title and author strings. Omitted year and isbn default to 0 and an empty string. The server assigns positive integer IDs. Invalid input returns 400 and missing books return 404. Errors include a JSON error field.
