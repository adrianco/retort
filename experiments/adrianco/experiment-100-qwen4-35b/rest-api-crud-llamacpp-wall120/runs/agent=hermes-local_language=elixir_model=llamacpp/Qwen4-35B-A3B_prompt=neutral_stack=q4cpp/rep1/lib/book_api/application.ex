defmodule BookApi.Application do
  @moduledoc """
  OTP application entry point for the Book API.

  Starts the pieces the service needs, in order:

    * `BookApi.Store` — the process that owns the SQLite connection.
    * `Bandit` — the HTTP server serving `BookApi.Router`.

  Both children can be switched off through application env
  (`:start_store?` / `:start_server?`). The test environment turns both off,
  so `mix test` runs without binding a port or touching the real database.
  """

  use Application
  require Logger

  @impl true
  def start(_type, _args) do
    children =
      if Application.get_env(:book_api, :start_store?, true) do
        [{BookApi.Store, [db_path: db_path()]}]
      else
        []
      end

    children =
      if Application.get_env(:book_api, :start_server?, true) do
        children ++ [{Bandit, plug: BookApi.Router, port: port()}]
      else
        children
      end

    Logger.info("Book API starting (port: #{port()}, database: #{db_path()})")

    Supervisor.start_link(children, strategy: :one_for_one, name: BookApi.Supervisor)
  end

  defp port, do: Application.get_env(:book_api, :port, 4000)
  defp db_path, do: Application.get_env(:book_api, :db_path, "books.db")
end
