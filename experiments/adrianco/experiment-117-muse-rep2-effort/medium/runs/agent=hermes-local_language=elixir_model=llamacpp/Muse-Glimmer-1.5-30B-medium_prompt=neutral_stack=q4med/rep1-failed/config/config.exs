import Config

config :books_api,
  port: (System.get_env("PORT") |> then(fn nil -> 4000; v -> String.to_integer(v) end)),
  db_path: System.get_env("BOOKS_API_DB", "books.db"),
  start_http: true

if Mix.env() == :test do
  config :books_api, start_http: false, db_path: "test_books.db"
end
