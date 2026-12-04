import Config

if config_env() == :test do
  config :book_api, start_http: false, database: ":memory:"
else
  config :book_api,
    start_http: true,
    database: System.get_env("BOOK_DB_PATH", "books.db"),
    port: String.to_integer(System.get_env("PORT", "4000"))
end
