import Config

port = String.to_integer(System.get_env("PORT", "8080"))

db_path =
  System.get_env("BOOKS_API_DB") ||
    Path.join(System.tmp_dir!(), "books_api_#{Mix.env()}.db")

config :books_api,
  port: port,
  db_path: db_path

# NOTE: Mix does NOT auto-load config/test.exs — it only loads this file.
# Test-environment config therefore lives here, guarded by Mix.env().
if Mix.env() == :test do
  # Each test case supervises its own Repo/Bandit on isolated resources
  # (see test/), so the application supervisor stays idle under mix test.
  config :books_api, start_children: false

  # Keep test output readable: Repo/Bandit log at debug/info level.
  config :logger, level: :warning
end
