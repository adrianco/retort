# Book collection API

Install Erlang/OTP 27 or newer with Inets and EUnit. OTP provides JSON support and the DETS embedded database. Run from this directory with write access for `books.dets`.

```sh
erlc -Werror books.erl
erl -noshell -s books main
```

The service listens on 127.0.0.1 and defaults to port 8080. Set `PORT` to change the port. Data persists across restarts. Run one instance per database file.

## Try the API

These examples assume an empty database.

```sh
base=http://127.0.0.1:8080
curl "$base/health"
curl -H 'Content-Type: application/json' -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441172719"}' "$base/books"
curl "$base/books"
curl "$base/books?author=Frank%20Herbert"
curl "$base/books/1"
curl -X PUT -H 'Content-Type: application/json' -d '{"title":"Dune (revised)"}' "$base/books/1"
curl -X DELETE "$base/books/1"
```

POST requires nonblank strings for title and author. Year accepts an integer and ISBN accepts a string. Both optional fields accept null. PUT preserves omitted fields and requires at least one recognized field. The author filter matches exactly, including case.

Responses are JSON. Creation returns 201 with the assigned ID and book fields. Other successful requests return 200. Invalid input returns 400 and missing books return 404. Use Content-Length for request bodies up to 1 MiB. Chunked requests are unsupported.

## Tests

Run the handler and database tests, including reopening the database.

```sh
erlc -Werror books.erl books_tests.erl
erl -noshell -eval 'halt(case eunit:test(books_tests,[verbose]) of ok -> 0; _ -> 1 end).'
```

To exercise the API over HTTP, compile with the HTTP flag and run EUnit again. This mode requires permission to listen on a temporary loopback port.

```sh
erlc -Werror -DHTTP books.erl books_tests.erl
erl -noshell -eval 'halt(case eunit:test(books_tests,[verbose]) of ok -> 0; _ -> 1 end).'
```
