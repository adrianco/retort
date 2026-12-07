defmodule BooksAPI.Application do
  @moduledoc false
  use Application
  require Logger

  @impl true
  def start(_type, _args) do
    children =
      if Application.get_env(:books_api, :start_servers, true) do
        port = Application.get_env(:books_api, :port, 4000)
        db_path = Application.get_env(:books_api, :db_path, "books.db")

        [
          {BooksAPI.Repo, db_path: db_path},
          %{
            id: :http,
            start: {Bandit, :start_link, [[plug: BooksAPI.Router, port: port]]}
          }
        ]
      else
        # Test environment: each test boots its own Repo/Bandit with
        # ephemeral resources (see config/config.exs).
        []
      end

    Logger.info("Starting BooksAPI with #{length(children)} child process(es)")

    Supervisor.start_link(children, strategy: :one_for_one, name: BooksAPI.Supervisor)
  end
end