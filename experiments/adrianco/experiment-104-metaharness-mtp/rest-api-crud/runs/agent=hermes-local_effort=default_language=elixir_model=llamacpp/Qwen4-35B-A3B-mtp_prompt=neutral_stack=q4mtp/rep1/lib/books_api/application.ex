defmodule BooksAPI.Application do
  @moduledoc """
  OTP application entry point. Supervises the SQLite-backed repo and,
  outside of the test environment, the Bandit HTTP server.
  """

  use Application

  @impl true
  def start(_type, _args) do
    children = [repo_child()] ++ http_children()

    Supervisor.start_link(children, strategy: :one_for_one, name: BooksAPI.Supervisor)
  end

  defp repo_child do
    {BooksAPI.Repo, db: db_path()}
  end

  defp http_children do
    if Application.get_env(:books_api, :start_http, true) do
      [
        %{
          id: :http,
          start: {Bandit, :start_link, [[plug: BooksAPI.Router, port: http_port()]]}
        }
      ]
    else
      []
    end
  end

  defp db_path do
    System.get_env("BOOKS_API_DB") ||
      Application.get_env(:books_api, :db_path, "books.db")
  end

  defp http_port do
    case System.get_env("PORT") do
      nil ->
        Application.get_env(:books_api, :port, 4000)

      value ->
        case Integer.parse(value) do
          {n, ""} when n > 0 -> n
          _other -> 4000
        end
    end
  end
end