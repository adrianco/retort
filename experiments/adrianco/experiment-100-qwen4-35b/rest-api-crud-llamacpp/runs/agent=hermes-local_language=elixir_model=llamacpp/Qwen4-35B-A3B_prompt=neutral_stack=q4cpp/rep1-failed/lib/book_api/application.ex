defmodule BookApi.Application do
  @moduledoc """
  OTP application entry point.

  Starts the database repo first, then (unless disabled via
  `:start_server`, as in the test environment) the HTTP server.
  """

  use Application
  require Logger

  @impl true
  def start(_type, _args) do
    children = [BookApi.Repo] ++ http_children()

    opts = [strategy: :one_for_one, name: BookApi.Supervisor]
    Supervisor.start_link(children, opts)
  end

  defp http_children do
    if Application.get_env(:book_api, :start_server, true) do
      port = Application.get_env(:book_api, :port, 4000)
      Logger.info("Book API HTTP server listening on port #{port}")

      [
        {Plug.Cowboy, scheme: :http, plug: BookApi.Router, options: [port: port]}
      ]
    else
      []
    end
  end
end