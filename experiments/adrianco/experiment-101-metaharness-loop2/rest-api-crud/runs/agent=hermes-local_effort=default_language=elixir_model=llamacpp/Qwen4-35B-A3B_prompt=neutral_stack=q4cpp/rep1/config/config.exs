import Config

# HTTP listener settings. Both values can be overridden at runtime with the
# PORT and BOOKS_API_DB environment variables (see BooksAPI.Application and
# BooksAPI.Repo).
config :books_api,
  start_http: true,
  port: 4000

config :books_api, BooksAPI.Repo, db: "books.db"

# Test-specific overrides. Mix only loads config/config.exs automatically,
# so the test environment tweaks live here.
if Mix.env() == :test do
  # Do not boot the HTTP listener during tests; the end-to-end tests start
  # Bandit themselves on an ephemeral port.
  config :books_api, start_http: false

  # Keep test data away from the development database.
  config :books_api, BooksAPI.Repo, db: Path.join(System.tmp_dir!(), "books_api_test.db")
end
