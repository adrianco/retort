import Config

config :book_api,
  # Path to the SQLite database file. Use ":memory:" for an ephemeral DB.
  db_path: System.get_env("BOOK_API_DB_PATH", "books.db"),
  # Port the HTTP server listens on.
  port: String.to_integer(System.get_env("PORT", "4000")),
  # Set to false (e.g. in tests) to run without starting the HTTP server.
  start_server: true

if Mix.env() == :test do
  import_config "test.exs"
end