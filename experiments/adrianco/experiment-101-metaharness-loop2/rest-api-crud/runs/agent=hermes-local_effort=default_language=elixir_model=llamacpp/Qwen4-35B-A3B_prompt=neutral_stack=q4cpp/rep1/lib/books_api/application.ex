defmodule BooksAPI.Application do
  @moduledoc false

  use Application

  require Logger

  @impl true
  def start(_type, _args) do
    # Make sure the dependency applications we build on are running before
    # we wire up our own tree (a no-op when the runtime already started them).
    {:ok, _} = Application.ensure_all_started(:bandit)
    {:ok, _} = Application.ensure_all_started(:exqlite)

    children = [BooksAPI.Repo] ++ http_children()

    Supervisor.start_link(children, strategy: :one_for_one, name: BooksAPI.Supervisor)
  end

  defp http_children do
    if Application.get_env(:books_api, :start_http, true) do
      port = http_port()
      Logger.info("BooksAPI HTTP listener starting on port #{port}")

      [
        %{
          id: :http_listener,
          start: {Bandit, :start_link, [[plug: BooksAPI.Router, port: port]]}
        }
      ]
    else
      []
    end
  end

  defp http_port do
    case System.get_env("PORT") do
      nil -> Application.get_env(:books_api, :port, 4000)
      value -> parse_port(value)
    end
  end

  defp parse_port(value) when is_binary(value) do
    case Integer.parse(value) do
      {port, ""} when port > 0 and port < 65_536 ->
        port

      _ ->
        Logger.warning(
          "Invalid PORT environment variable #{inspect(value)}, falling back to 4000"
        )

        4000
    end
  end
end
