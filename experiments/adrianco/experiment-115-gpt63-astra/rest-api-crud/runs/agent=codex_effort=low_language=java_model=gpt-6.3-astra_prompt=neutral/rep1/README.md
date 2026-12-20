# Book collection API

Use JDK 17 and Maven 3.9 or later. From this directory, run

```sh
mvn package
java -jar target/books-1.0.jar
```

The package step runs the integration tests. Run them separately with
`mvn test`. Tests use in-memory H2. The Spring Boot service creates
`books.mv.db` in its working directory and reuses it across restarts.

Try these requests in another terminal. Replace 1 with the ID returned by POST.

```sh
base=http://localhost:8080
curl "$base/health"
curl -i -X POST "$base/books" -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"0441172717"}'
curl "$base/books"
curl "$base/books?author=Frank%20Herbert"
curl "$base/books/1"
curl -X PUT "$base/books/1" -H 'Content-Type: application/json' \
  -d '{"title":"Dune Messiah","author":"Frank Herbert","year":1969}'
curl -i -X DELETE "$base/books/1"
```

POST returns 201 with the book and a Location header. PUT replaces the
whole record. Both require nonblank title and author strings (400 otherwise).
The integer year and ISBN string default to null. The author filter matches
exactly, including case. GET and PUT return 200 on success. DELETE returns
204 with an empty body. Missing IDs return 404.
