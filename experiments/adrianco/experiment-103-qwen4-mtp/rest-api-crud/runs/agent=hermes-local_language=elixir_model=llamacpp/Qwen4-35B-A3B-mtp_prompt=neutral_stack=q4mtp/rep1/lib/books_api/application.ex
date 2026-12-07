defmodule BooksAPI.Application do
  @moduledoc """
  OTP application entry point.

  Boots the SQLite-backed repository and the Bandit HTTP server. In the test
  environment `:start_children` is false (see config/config.exs), because each
  test case supervises its own Repo/Bandit on isolated resources instead.
  """

  use Application

  @impl true
  def start(_type, _args) do
    Supervisor.start_link(children(), strategy: :one_for_one, name: BooksAPI.Supervisor)
  end

  defp children do
    if Application.get_env(:books_api, :start_children, true) do
      port = Application.get_env(:books_api, :port, 8080)

      [
        BooksAPI.Repo,
        %{
          id: :http,
          start: {Bandit, :start_link, [[plug: BooksAPI.Router, port: port]]}
        }
      ]
    else
      []
    end
  end
end
