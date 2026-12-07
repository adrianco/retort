defmodule BooksAPI.MixProject do
  use Mix.Project

  def project do
    [
      app: :books_api,
      version: "0.1.0",
      elixir: "~> 1.15",
      start_permanent: Mix.env() == :prod,
      deps: deps(),
      elixirc_paths: elixirc_paths(Mix.env())
    ]
  end

  defp elixirc_paths(:test), do: ["lib", "test/support"]
  defp elixirc_paths(_env), do: ["lib"]

  def application do
    [
      extra_applications: [:logger],
      mod: {BooksAPI.Application, []}
    ]
  end

  defp deps do
    [
      {:plug, "~> 1.20"},
      {:bandit, "~> 1.15"},
      {:exqlite, "~> 0.43"},
      {:jason, "~> 1.4"}
    ]
  end
end
