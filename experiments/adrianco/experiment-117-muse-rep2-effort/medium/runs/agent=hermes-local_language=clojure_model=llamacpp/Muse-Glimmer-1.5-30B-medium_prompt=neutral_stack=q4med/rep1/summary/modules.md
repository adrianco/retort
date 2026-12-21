# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/book_api/core.clj | Compojure routes, Jetty bootstrap, JSON body parsing + exception middleware | `app`, `-main` |
| src/book_api/handlers.clj | Request handlers for each route + input validation | `handle-health`, `handle-create`, `handle-list`, `handle-get`, `handle-update`, `handle-delete`, `validate-book` |
| src/book_api/db.clj | SQLite persistence via `clojure.java.jdbc` | `make-spec`, `init!`, `insert-book!`, `get-by-id`, `list-books`, `update-book!`, `delete-book!` |
| test/book_api/handlers_test.clj | Ring-mock integration tests | 6 `deftest` functions |
| test/book_api/test_runner.clj | clojure.test runner with non-zero exit on failure | `-main` |
