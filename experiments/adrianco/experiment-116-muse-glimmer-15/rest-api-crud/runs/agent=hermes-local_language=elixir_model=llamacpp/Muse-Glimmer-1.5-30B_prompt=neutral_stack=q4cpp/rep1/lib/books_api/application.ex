defmodule BooksApi.Application do
  @moduledoc false
  use Application

  @impl true
  def start(_type, _args) do
    port = Application.get_env(:books_api, :port, 4000)
    db_path = Application.get_env(:books_api, :db_path, "books.db")

    children =
      if port == 0 do
        # Test env: tests start Repo + Bandit themselves on ephemeral ports
        [{BooksApi.Repo, db_path: db_path}]
      else
        [
          {BooksApi.Repo, db_path: db_path},
          %{id: :http, start: {Bandit, :start_link, [[plug: BooksApi.Router, port: port]]}}
        ]
      end

    Supervisor.start_link(children, strategy: :one_for_one, name: BooksApi.Supervisor)
  end
end
