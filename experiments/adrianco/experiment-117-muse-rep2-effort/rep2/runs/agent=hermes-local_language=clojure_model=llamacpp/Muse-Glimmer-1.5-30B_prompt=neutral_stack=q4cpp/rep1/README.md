Book API — Clojure REST service
================================

A REST API for managing a book collection, backed by SQLite.

Endpoints
---------
- GET    /health          Health check -> {"status":"ok"}
- POST   /books           Create a book: {"title","author","year","isbn"} (title and author required)
- GET    /books           List all books; optional ?author=<substring> filter (case-insensitive)
- GET    /books/{id}      Get one book
- PUT    /books/{id}      Replace a book (title and author required)
- DELETE /books/{id}      Delete a book (204 on success)

Errors are JSON: {"error": "..."} with 400 (validation / malformed JSON /
non-integer id) or 404 (unknown id / route). Successful creation returns
201 with a Location header.

Setup
-----
Requires the Clojure CLI (`clj`) and a JDK. No other setup is needed;
dependencies are fetched from Maven Central on first run.

Run
---
    clj -M -m book-api.core

By default it listens on port 3000 and uses a `books.db` SQLite file in
the working directory. Override with environment variables:

    PORT=8080 BOOKS_DB=/tmp/books.db clj -M -m book-api.core

Example
-------
    curl -X POST localhost:3000/books -H 'Content-Type: application/json' \
      -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441172719"}'
    curl 'localhost:3000/books?author=herbert'
    curl localhost:3000/health

Tests
-----
    clj -M:test

Runs 6 integration tests (ring-mock against a fresh temporary SQLite
database per test) covering health, CRUD, validation, the author
filter, and 404 handling.

Stack: Compojure 1.7.1, Ring/Jetty 1.12.2, Cheshire, clojure.java.jdbc,
SQLite JDBC.
