import Config

config :book_api, ecto_repos: [BookApi.Repo]

config :book_api, BookApi.Repo,
  database: Path.expand("../priv/book_api_#{config_env()}.db", __DIR__),
  pool_size: 5

# Skip starting the HTTP listener under test; tests call the router directly.
config :book_api, :start_server, config_env() != :test

if config_env() == :test do
  config :logger, level: :warning
end
