import Config

# Note: Mix only auto-loads config/config.exs (there is no config/test.exs),
# so test-specific settings live here behind the Mix.env() guard.

config :books_api,
  db_path: Path.expand("books.db", File.cwd!()),
  port: 4000

if Mix.env() == :test do
  config :books_api,
    db_path: Path.join(System.tmp_dir!(), "books_api_test.db"),
    start_http: false
end