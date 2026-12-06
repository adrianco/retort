import Config

config :book_api, ecto_repos: [BookApi.Repo]

config :book_api, BookApi.Repo,
  database: Path.join(__DIR__, "priv/repo/books.db"),
  pool_size: 1,
  stacktrace: true,
  show_sensitive_data_on_connection: true

config :book_api, :http_port, 4000

config :logger, :level, :info

if config_env() == :test do
  config :book_api, BookApi.Repo,
    database: Path.join(__DIR__, "priv/repo/books_test.db")
end
