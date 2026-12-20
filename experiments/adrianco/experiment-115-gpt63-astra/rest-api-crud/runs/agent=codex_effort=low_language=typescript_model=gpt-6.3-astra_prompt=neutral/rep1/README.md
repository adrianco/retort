# Book collection API

Use Node.js 24.12+ or 26+ with npm. The service uses Node's HTTP and SQLite modules. Only development tools require installation.

```sh
npm ci
npm run build
npm test
npm start
```

The server defaults to port 3000 and persists books in `books.sqlite` in the working directory. Set `PORT` and `DB_PATH` to override these defaults. The build emits JavaScript in `dist`, which you can run with `node dist/server.js`. Tests exercise the HTTP handler in process with isolated in-memory databases.

```sh
curl -H 'Content-Type: application/json' -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"0441172717"}' http://localhost:3000/books
curl 'http://localhost:3000/books?author=Frank%20Herbert'
```

| Request | Success |
| --- | --- |
| GET /health | 200 with status ok |
| POST /books | 201 with the created book and Location header |
| GET /books | 200 with an array, optionally filtered by exact author |
| GET /books/{id} | 200 with the book |
| PUT /books/{id} | 200 with the replacement book |
| DELETE /books/{id} | 200 with the deleted ID |

POST and PUT require nonblank title and author strings. Optional year (integer) and isbn (string) default to null, including on replacement. Responses are JSON. Invalid input returns 400, missing books return 404 and unsupported methods return 405.
