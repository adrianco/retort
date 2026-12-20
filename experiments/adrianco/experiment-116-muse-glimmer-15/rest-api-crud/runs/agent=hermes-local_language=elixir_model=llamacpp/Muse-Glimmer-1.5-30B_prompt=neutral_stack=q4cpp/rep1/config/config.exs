import Config

config :books_api,
  port: System.get_env("PORT") |> then(fn nil -> 4000; v -> String.to_integer(v) end),
  db_path: System.get_env("BOOKS_API_DB", "books.db")

if Mix.env() == :test do
  config :books_api,
    port: 0,
    db_path: System.get_env("BOOKS_API_DB", "test_books.db")
end
