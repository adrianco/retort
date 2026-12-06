# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/book_api/core.clj | HTTP routing, validation, JSON responses, Jetty server | `make-app`, `-main`, `default-db-spec` |
| src/book_api/db.clj | SQLite persistence (CRUD) via clojure.java.jdbc | `init-db!`, `add-book!`, `all-books`, `all-books-by-author`, `find-book-by-id`, `update-book!`, `delete-book!` |
| test/book_api/core_test.clj | Integration tests exercising all routes | 8 `deftest` functions |
| project.clj | Leiningen project definition / dependencies | `book-api.core` main |
| README.md | Setup, run, and API usage documentation | — |
