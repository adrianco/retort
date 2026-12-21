defmodule BooksApi.Application do
  @moduledoc false
  use Application

  @impl true
  def start(_type, _args) do
    port = Application.get_env(:books_api, :port, 4000)
    db_path = Application.get_env(:books_api, :db_path, "books.db")

    children =
      [{BooksApi.Repo, db_path}] ++
        if Application.get_env(:books_api, :start_http, true) do
          [%{id: :http, start: {Bandit, :start_link, [[plug: BooksApi.Router, port: port]]}}]
        else
          []
        end

    Supervisor.start_link(children, strategy: :one_for_one, name: BooksApi.Supervisor)
  end
end
