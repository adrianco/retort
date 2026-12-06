defmodule BookApi.Application do
  use Application

  @impl true
  def start(_type, _args) do
    children = [
      BookApi.Repo,
      {Plug.Cowboy,
       plug: BookApi.BooksApi,
       scheme: :http,
       options: [port: Application.get_env(:book_api, :http_port, 4000)]}
    ]

    opts = [strategy: :one_for_one, name: BookApi.Supervisor]
    Supervisor.start_link(children, opts)
  end
end
