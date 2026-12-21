import Config

port =
  case System.get_env("PORT") do
    nil ->
      4000

    "" ->
      4000

    value ->
      case Integer.parse(value) do
        {p, ""} -> p
        _ -> 4000
      end
  end

db_path =
  System.get_env("BOOKS_API_DB") ||
    if Mix.env() == :test, do: "books_test.db", else: "books.db"

config :books_api,
  port: port,
  db_path: db_path,
  start_http: Mix.env() != :test
