defmodule BookApi.Application do
  @moduledoc false
  use Application

  @impl true
  def start(_type, _args) do
    children = [BookApi.Repo] ++ server_children()

    Supervisor.start_link(children, strategy: :one_for_one, name: BookApi.Supervisor)
  end

  defp server_children do
    if Application.get_env(:book_api, :start_server, true) do
      port = Application.get_env(:book_api, :port, 4000)
      [{Plug.Cowboy, scheme: :http, plug: BookApi.Router, options: [port: port]}]
    else
      []
    end
  end
end
