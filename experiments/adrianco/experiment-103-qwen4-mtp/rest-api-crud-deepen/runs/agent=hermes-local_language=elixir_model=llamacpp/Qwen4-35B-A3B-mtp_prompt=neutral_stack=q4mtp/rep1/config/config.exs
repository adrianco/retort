import Config

# NOTE: Mix only auto-loads this file (config/config.exs). Environment-specific
# overrides live here behind Mix.env() checks rather than in config/test.exs,
# which Mix would never read.

config :books_api,
  port: String.to_integer(System.get_env("PORT", "4000")),
  db_path: System.get_env("BOOKS_API_DB", "books.db")

if Mix.env() == :test do
  # Tests boot their own Repo/Bandit with ephemeral resources instead of the
  # application supervisor starting the dev DB and port.
  config :books_api, start_servers: false
end