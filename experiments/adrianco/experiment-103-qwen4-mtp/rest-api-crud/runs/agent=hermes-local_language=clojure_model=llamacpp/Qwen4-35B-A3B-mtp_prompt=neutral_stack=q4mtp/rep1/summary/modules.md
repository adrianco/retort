# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/book_api/core.clj | Ring app wiring, Compojure routes, middleware stack, Jetty entry point | `app`, `-main`, `api-routes` |
| src/book_api/handlers.clj | Ring request handlers, JSON responses, body parsing + validation | `health`, `list-books`, `create-book`, `get-book`, `update-book`, `delete-book`, `wrap-parse-body`, `not-found` |
| src/book_api/db.clj | SQLite storage layer via clojure.java.jdbc | `db-spec`, `init-db!`, `insert-book!`, `list-books`, `get-book`, `update-book!`, `delete-book!` |
| test/book_api/handlers_test.clj | Full-app integration tests (routes + middleware + SQLite temp DB) | 8 `deftest` functions |
| test/book_api/test_runner.clj | Test entry point; exits non-zero on failure | `-main` |
