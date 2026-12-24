# Book Collection API

A REST API for managing a book collection, built with FastAPI and SQLite.

## Setup

Requires Python 3.11 or later.

```sh
python3 -m venv venv
source venv/bin/activate
pip install -r requirements.txt
```

## Run

```sh
uvicorn books_api.main:app
```

The API listens on http://127.0.0.1:8000, with interactive documentation at
`/docs`. Data is stored in `books.db` in the current directory, which is created
on first start. Set `BOOKS_DB` to use a different file:

```sh
BOOKS_DB=/path/to/library.db uvicorn books_api.main:app
```

## Test

```sh
pytest
```

## Endpoints

| Method | Path          | Description                        | Success | Errors   |
| ------ | ------------- | ---------------------------------- | ------- | -------- |
| POST   | `/books`      | Create a book                      | 201     | 422      |
| GET    | `/books`      | List books, optionally `?author=`  | 200     |          |
| GET    | `/books/{id}` | Get one book                       | 200     | 404, 422 |
| PUT    | `/books/{id}` | Replace a book                     | 200     | 404, 422 |
| DELETE | `/books/{id}` | Delete a book (empty response)     | 204     | 404, 422 |
| GET    | `/health`     | Check the service and its database | 200     | 503      |

### Book fields

| Field    | Type    | Required | Rules                             |
| -------- | ------- | -------- | --------------------------------- |
| `title`  | string  | yes      | 1–500 characters, not blank       |
| `author` | string  | yes      | 1–500 characters, not blank       |
| `year`   | integer | no       | 1–9999                            |
| `isbn`   | string  | no       | 1–32 characters                   |

### Behaviour worth knowing

- `?author=` matches any part of the author's name, ignoring case.
- `PUT` replaces the whole book: `title` and `author` are required, and `year`
  or `isbn` is cleared if left out.
- ISBNs are stored as given. Their format is not checked, and two books may
  share one.
- Errors are JSON with a `detail` key: a message for 404, or a list of
  `{loc, msg, type}` entries for 422 (invalid input).

### Example

```sh
curl -i http://127.0.0.1:8000/books \
  -H 'Content-Type: application/json' \
  -d '{"title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "9780441013593"}'

curl 'http://127.0.0.1:8000/books?author=herbert'
```
