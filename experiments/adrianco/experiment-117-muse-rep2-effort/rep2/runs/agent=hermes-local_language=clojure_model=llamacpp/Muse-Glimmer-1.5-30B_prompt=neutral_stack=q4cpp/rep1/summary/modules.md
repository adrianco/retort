# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/book_api/core.clj | Jetty entry point; reads PORT / BOOKS_DB env, starts the app | `-main` |
| src/book_api/handlers.clj | Compojure routes, JSON encoding, validation, body-parse/exception middleware | `app`, `json-response`, `error-response`, `validate-book!` |
| src/book_api/db.clj | SQLite persistence via clojure.java.jdbc; schema + CRUD queries | `db-spec`, `init-db!`, `create-book!`, `find-books`, `find-book`, `update-book!`, `delete-book!` |
| test/book_api/handlers_test.clj | ring-mock integration tests over a fresh temp SQLite DB | 6 `deftest`s |
| test/book_api/test_runner.clj | clojure.test runner; non-zero exit on failure | `-main` |
