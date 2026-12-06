defmodule BookApi.Application do
  @moduledoc """
  OTP application entry point.

  Starts the SQLite-backed `BookApi.DB` server and the Cowboy HTTP server that
  serves `BookApi.Router`.
  """

  use Application

  require Logger

  @impl true
  def start(_type, _args) do
    children = [
      BookApi.DB,
      {Plug.Cowboy, scheme: :http, plug: BookApi.Router, options: [port: port()]}
    ]

    Logger.info("Starting Book API on port #{port()}")

    opts = [strategy: :one_for_one, name: BookApi.Supervisor]
    Supervisor.start_link(children, opts)
  end

  defp port do
    case System.get_env("PORT") do
      nil -> 4000
      port -> String.to_integer(port)
    end
  end
end