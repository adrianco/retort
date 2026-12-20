# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/books_app.erl | OTP application callback; starts the supervisor | `start/2`, `stop/1` |
| src/books_sup.erl | Supervisor for the server worker (one_for_one) | `start_link/1`, `init/1` |
| src/books_server.erl | gen_server: inits Mnesia storage and starts the Cowboy listener/router | `start_link/0`, `init/1` |
| src/books_store.erl | Mnesia-backed CRUD, validation, JSON conversion, ETS id counter | `create/1`, `list_all/0`, `list_by_author/1`, `get_book/1`, `update/2`, `delete/1`, `init_storage/1`, `clear_all/0` |
| src/books_handler.erl | Cowboy handler for `/books` and `/books/{id}` | `init/2` |
| src/health_handler.erl | Cowboy handler for `/health` | `init/2` |
| src/books.app.src | Application resource file (deps, env, modules) | application `books` |
| test/books_api_tests.erl | EUnit HTTP integration suite over a live server on an ephemeral port | 8 test functions |
