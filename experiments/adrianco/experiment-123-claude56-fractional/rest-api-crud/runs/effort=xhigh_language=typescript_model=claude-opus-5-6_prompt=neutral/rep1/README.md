# Book Collection API

A REST API for managing a book collection, written in TypeScript with
[Express](https://expressjs.com). Books are stored in SQLite through Node's built-in
`node:sqlite` module, so there is no database server or native add-on to install.

## Setup

Requires Node.js 22.18 or newer. (On Node 22, `node:sqlite` prints an
`ExperimentalWarning`; it is harmless.)

```sh
npm install
npm run build
npm start        # http://localhost:3000
```

| Environment variable | Default    | Purpose                                                |
| -------------------- | ---------- | ------------------------------------------------------ |
| `PORT`               | `3000`     | Port to listen on                                      |
| `DATABASE_PATH`      | `books.db` | SQLite file, created if missing (`:memory:` also works) |

Other commands:

```sh
npm run dev      # run from source, restarting on changes
npm test         # type-check, then run the tests
```

## API

| Method and path     | Success            | Errors        |
| ------------------- | ------------------ | ------------- |
| `GET /health`       | 200                | 503           |
| `POST /books`       | 201 + `Location`   | 400, 415      |
| `GET /books`        | 200                | 400           |
| `GET /books/{id}`   | 200                | 400, 404      |
| `PUT /books/{id}`   | 200                | 400, 404, 415 |
| `DELETE /books/{id}`| 204, empty body    | 400, 404      |

### Book fields

| Field    | Type    | Rules                                             |
| -------- | ------- | ------------------------------------------------- |
| `id`     | integer | Assigned by the server; ignored in request bodies |
| `title`  | string  | Required, not blank                               |
| `author` | string  | Required, not blank                               |
| `year`   | integer | Optional, 0 to 9999                               |
| `isbn`   | string  | Optional, not blank                               |

Strings are trimmed, unknown fields are ignored, and optional fields that are not set are
returned as `null`. ISBNs are stored as given: neither their format nor their uniqueness is
checked, so a collection can hold several copies of a book.

### Behaviour worth knowing

- `GET /books?author=herbert` matches any part of the author's name, ignoring case.
- `PUT` replaces the whole book: `title` and `author` are required, and leaving out `year` or
  `isbn` clears it.

### Example

```sh
curl -i localhost:3000/books \
  -H 'Content-Type: application/json' \
  -d '{"title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "978-0-441-17271-9"}'
```

```
HTTP/1.1 201 Created
Location: /books/1

{"id":1,"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0-441-17271-9"}
```

### Errors

Every error is a JSON object with an `error` message. Validation failures also list each
invalid field:

```json
{
  "error": "Validation failed",
  "details": [{ "field": "title", "message": "is required" }]
}
```

## Layout

```
src/server.ts       Entry point: configuration, startup and shutdown
src/app.ts          Routes and error handling
src/validation.ts   Request validation
src/repository.ts   SQLite storage
test/               API tests over real HTTP, plus an on-disk persistence test
```
