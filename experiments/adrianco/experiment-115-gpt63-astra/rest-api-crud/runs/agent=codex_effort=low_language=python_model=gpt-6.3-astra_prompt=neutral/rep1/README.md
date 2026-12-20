# Book collection API

Use Python 3.9 or newer. The service and tests use the standard library only.
From this directory run `python3 app.py`. The local development server listens
on 127.0.0.1 port 8000 and creates SQLite file `books.db` on startup.
Set `PORT` or `BOOKS_DB` to change the port or database file.

Run the integration tests with `python3 -m unittest -v`. Each test uses
a temporary database and calls the WSGI application directly.

## Example session

```sh
base=http://127.0.0.1:8000
curl "$base/health"
curl -i -H 'Content-Type: application/json' -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"0441172717"}' "$base/books"
curl "$base/books"
curl "$base/books?author=Frank%20Herbert"
# Substitute the ID returned by POST if it differs from 1.
curl "$base/books/1"
curl -X PUT -H 'Content-Type: application/json' -d '{"title":"Dune Messiah","author":"Frank Herbert","year":1969}' "$base/books/1"
curl -X DELETE "$base/books/1"
```

POST creates a book and returns 201 with the book and a Location header.
PUT replaces an existing book. Both require nonblank title and author strings.
Optional year (integer) and isbn (string) default to null, including on replacement.
JSON bodies may be up to 1 MiB. GET lists books in ID order with optional
exact, case-sensitive author matching. Successful reads, replacements and
deletions return 200. DELETE returns the deleted ID under `deleted`.
Errors include a JSON `error` field with status 400 for invalid input,
404 for missing resources or 405 for unsupported methods.
