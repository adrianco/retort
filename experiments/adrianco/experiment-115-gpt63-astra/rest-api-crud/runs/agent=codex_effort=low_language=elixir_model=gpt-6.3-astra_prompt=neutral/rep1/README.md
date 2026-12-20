# Book collection API

Use Elixir 1.20 with Erlang/OTP 29 and Hex. Run `mix local.hex` if Hex is missing.

```sh
mix deps.get
mix test
mix run --no-halt
```

Bandit listens on port 4000 by default. Set PORT to change it. Run one server per database. The embedded Erlang DETS database lives in books.dets in the working directory. Tests use separate temporary databases.

```sh
base=http://localhost:4000
curl "$base/health"
curl -H 'Content-Type: application/json' -d '{"title":"Kindred","author":"Octavia Butler","year":1979,"isbn":"9780807083697"}' "$base/books"
curl "$base/books"
curl "$base/books?author=Octavia%20Butler"
# Substitute the ID returned by POST for 1.
curl "$base/books/1"
curl -X PUT -H 'Content-Type: application/json' -d '{"year":1979}' "$base/books/1"
curl -X DELETE "$base/books/1"
```

POST requires nonblank title and author strings and returns the created book with status 201. Year accepts an integer and isbn accepts a string. Both are optional and can be cleared with null. PUT merges supplied fields and requires at least one recognized field. The author filter matches exactly, including case. DELETE returns the removed book. Successful reads, updates and deletions return 200.

Errors are JSON objects with an error field. Invalid JSON objects return 400, invalid fields return 422, and missing books return 404.
