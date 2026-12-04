# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/books/core.clj | Entry point: reads BOOKS_DB/PORT env, inits DB, starts Jetty | `-main` |
| src/books/app.clj | Ring/Compojure HTTP routes + JSON (de)serialization and request helpers | `make-app` |
| src/books/db.clj | SQLite persistence via next.jdbc | `datasource`, `init!`, `ping`, `create-book!`, `find-book`, `list-books`, `update-book!`, `delete-book!` |
| src/books/validation.clj | Input validation/normalisation of book payloads | `validate-book` |
| test/books/api_test.clj | Ring-mock API integration tests | 5 `deftest` forms |
| test/books/test_runner.clj | clojure.test runner with non-zero exit on failure | `-main` |
