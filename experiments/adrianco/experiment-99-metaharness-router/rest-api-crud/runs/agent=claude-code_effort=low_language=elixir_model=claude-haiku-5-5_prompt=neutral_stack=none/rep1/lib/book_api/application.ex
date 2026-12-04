defmodule BookApi.Application do
  @moduledoc false
  use Application

  @impl true
  def start(_type, _args) do
    children =
      [
        {BookApi.Store,
         name: BookApi.Store, database: Application.get_env(:book_api, :database, "books.db")}
      ] ++ http_children()

    Supervisor.start_link(children, strategy: :one_for_one, name: BookApi.Supervisor)
  end

  defp http_children do
    if Application.get_env(:book_api, :start_http, true) do
      port = Application.get_env(:book_api, :port, 4000)
      [{Bandit, plug: BookApi.Router, port: port}]
    else
      []
    end
  end
end
