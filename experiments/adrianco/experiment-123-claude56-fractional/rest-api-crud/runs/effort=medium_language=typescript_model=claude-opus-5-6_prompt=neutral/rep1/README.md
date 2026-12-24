# Book Collection API

A REST API for managing books, written in TypeScript with Express 5. Data is stored in SQLite
through Node's built-in `node:sqlite` module, so there is no native add-on to compile.

## Setup and run

Requires Node.js 22.13 or later. Some Node versions print an experimental warning for
`node:sqlite`; it is harmless.

```sh
npm install
npm run build
npm start        # http://localhost:3000
npm test         # builds, then runs the test suite
```

| Variable  | Default    | Purpose              |
| --------- | ---------- | -------------------- |
| `PORT`    | `3000`     | Port to listen on    |
| `DB_PATH` | `books.db` | SQLite database file |

## Endpoints

| Method and path     | Description                             | Success | Errors   |
| ------------------- | --------------------------------------- | ------- | -------- |
| `GET /health`       | Health check, including the database    | 200     | 503      |
| `POST /books`       | Create a book                           | 201     | 400      |
| `GET /books`        | List books, optionally with `?author=`  | 200     | 400      |
| `GET /books/{id}`   | Get one book                            | 200     | 400, 404 |
| `PUT /books/{id}`   | Replace a book                          | 200     | 400, 404 |
| `DELETE /books/{id}`| Delete a book (empty response)          | 204     | 400, 404 |

```sh
curl -X POST localhost:3000/books -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441013593"}'
# {"id":1,"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441013593"}

curl 'localhost:3000/books?author=Frank%20Herbert'
```

## Behaviour

- `title` and `author` are required, non-empty strings. `year` (integer) and `isbn` (string) are
  optional and returned as `null` when absent.
- ISBNs are not checked for format or uniqueness, so a collection can hold several copies.
- `PUT` is a full replacement: `title` and `author` are required, and an omitted `year` or `isbn`
  is cleared.
- `?author=` matches the whole name, ignoring ASCII case. An empty value returns all books.
- Errors look like `{"error": "Validation failed", "details": ["title is required"]}`; `details`
  is present only for validation failures.
