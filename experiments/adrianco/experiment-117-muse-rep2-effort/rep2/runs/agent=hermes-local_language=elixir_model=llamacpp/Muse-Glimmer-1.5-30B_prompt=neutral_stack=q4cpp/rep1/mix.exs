defmodule BooksApi.MixProject do
  use Mix.Project

  def project do
    [
      app: :books_api,
      version: "0.1.0",
      elixir: "~> 1.20",
      start_permanent: Mix.env() == :prod,
      deps: deps()
    ]
  end

  def application do
    [
      extra_applications: [:logger, :exqlite, :inets],
      mod: {BooksApi.Application, []}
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
