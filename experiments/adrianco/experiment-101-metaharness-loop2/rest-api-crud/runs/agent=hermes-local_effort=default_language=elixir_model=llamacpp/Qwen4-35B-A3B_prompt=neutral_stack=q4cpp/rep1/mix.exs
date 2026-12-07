defmodule BooksAPI.MixProject do
  use Mix.Project

  def project do
    [
      app: :books_api,
      version: "0.1.0",
      elixir: "~> 1.15",
      start_permanent: Mix.env() == :prod,
      deps: deps()
    ]
  end

  # Run "mix help compile.app" to learn about applications.
  def application do
    [
      extra_applications: [:logger],
      mod: {BooksAPI.Application, []}
    ]
  end

  # Run "mix help deps" to learn about dependencies.
  defp deps do
    [
      # HTTP server and routing
      {:plug, "~> 1.20"},
      {:bandit, "~> 1.15"},
      # JSON encoding/decoding
      {:jason, "~> 1.4"},
      # SQLite driver (NIF, compiles the bundled SQLite amalgamation)
      {:exqlite, "~> 0.43"}
    ]
  end
end
