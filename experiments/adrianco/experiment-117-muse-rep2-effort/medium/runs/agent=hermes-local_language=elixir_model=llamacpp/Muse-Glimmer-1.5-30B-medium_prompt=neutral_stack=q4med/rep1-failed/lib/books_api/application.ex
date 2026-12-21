defmodule BooksAPI.Application do
  use Application

  @impl true
  def start(_type, _args) do
    port = Application.get_env(:books_api, :port, 4000)
    start_http = Application.get_env(:books_api, :start_http, true)

    children =
      [{BooksAPI.Repo, []}] ++
        if start_http do
          [%{id: :http, start: {Bandit, :start_link, [[plug: BooksAPI.Router, port: port]]}}]
        else
          []
        end

    Supervisor.start_link(children, strategy: :one_for_one, name: BooksAPI.Supervisor)
  end
end
