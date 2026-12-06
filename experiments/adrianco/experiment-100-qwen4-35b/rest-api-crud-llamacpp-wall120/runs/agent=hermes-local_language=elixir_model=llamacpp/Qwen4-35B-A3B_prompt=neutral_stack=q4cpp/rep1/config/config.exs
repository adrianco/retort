import Config

# The HTTP port and the SQLite database location can both be overridden with
# environment variables (see README.md).
config :book_api,
  port: String.to_integer(System.get_env("PORT") || "4000"),
  db_path: System.get_env("BOOK_API_DB") || "books.db",
  start_store?: true,
  start_server?: true

if Mix.env() == :test do
  # Keep `mix test` free of a running HTTP server and of the real database;
  # tests start their own store against temporary database files.
  config :book_api,
    start_store?: false,
    start_server?: false

  config :logger, level: :warning
else
  config :logger, level: :info
end
