# Book Collection API

A REST API for managing a book collection, written in TypeScript with
[Express 5](https://expressjs.com/). Data is stored in SQLite using Node's
built-in [`node:sqlite`](https://nodejs.org/api/sqlite.html) module, so there is
no database server to run and no native addon to compile.

## Requirements

- Node.js 22.13 or later (some versions print an `ExperimentalWarning` for
  SQLite, which is harmless)

## Setup and run

```sh
npm install
npm run build
npm start
```

The server listens on `http://127.0.0.1:3000` and creates `books.db` in the
current directory.

| Variable  | Default     | Description                                               |
| --------- | ----------- | --------------------------------------------------------- |
| `PORT`    | `3000`      | Port to listen on                                         |
| `HOST`    | `127.0.0.1` | Interface to bind. Use `0.0.0.0` to accept remote clients |
| `DB_PATH` | `books.db`  | SQLite database file (`:memory:` for a throwaway one)     |

```sh
PORT=8080 DB_PATH=data/library.db npm start
```

There is no authentication, so take care before exposing the server to a network.

## Test

```sh
npm test
```

This builds the project and runs the tests with Node's test runner. API tests
start the app on a random port with an in-memory database.

## API

| Method   | Path          | Description                           | Success | Errors        |
| -------- | ------------- | ------------------------------------- | ------- | ------------- |
| `GET`    | `/health`     | Checks the service and database       | 200     | 503           |
| `POST`   | `/books`      | Create a book                         | 201     | 400, 413, 415 |
| `GET`    | `/books`      | List books, optionally `?author=NAME` | 200     | 400           |
| `GET`    | `/books/{id}` | Get one book                          | 200     | 400, 404      |
| `PUT`    | `/books/{id}` | Replace a book                        | 200     | 400, 404, 413, 415 |
| `DELETE` | `/books/{id}` | Delete a book                         | 204     | 400, 404      |

### Book fields

| Field    | Type    | Required | Rules                              |
| -------- | ------- | -------- | ---------------------------------- |
| `title`  | string  | yes      | Not blank, at most 500 characters  |
| `author` | string  | yes      | Not blank, at most 500 characters  |
| `year`   | integer | no       | Between -9999 and 9999             |
| `isbn`   | string  | no       | Not blank, at most 32 characters   |

- Text is trimmed. Omitted optional fields are stored as `null`. Unknown fields,
  including `id`, are ignored.
- The ISBN format and checksum are not verified, and duplicates are allowed (for
  example, two copies of the same book).
- `PUT` replaces the whole book: `title` and `author` are required, and any
  optional field you leave out is cleared.
- `?author=` matches the whole name, ignoring case. A blank value lists all books.

### Examples

```sh
curl -i -X POST http://127.0.0.1:3000/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441013593"}'
# 201 {"id":1,"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441013593"}

curl 'http://127.0.0.1:3000/books?author=frank%20herbert'
curl http://127.0.0.1:3000/books/1

curl -X PUT http://127.0.0.1:3000/books/1 \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune Messiah","author":"Frank Herbert","year":1969}'

curl -i -X DELETE http://127.0.0.1:3000/books/1
```

### Errors

Errors are returned as JSON. Validation failures list each problem:

```json
{
  "error": "Validation failed",
  "details": [{ "field": "title", "message": "title is required" }]
}
```

## Layout

```
src/server.ts      entry point: configuration, startup, shutdown
src/app.ts         routes and error handling
src/validation.ts  request body validation
src/repository.ts  SQLite schema and queries
test/              API, persistence and validation tests
```
