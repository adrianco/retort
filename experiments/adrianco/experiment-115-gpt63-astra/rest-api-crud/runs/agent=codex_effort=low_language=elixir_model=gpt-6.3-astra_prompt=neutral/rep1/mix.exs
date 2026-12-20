defmodule Books.MixProject do
  use Mix.Project

  def project,
    do: [
      app: :books,
      version: "0.1.0",
      elixir: "~> 1.18",
      deps: [{:bandit, "~> 1.15.0"}, {:plug, "~> 1.16"}]
    ]

  def application, do: [mod: {Books, [test: Mix.env() == :test]}, extra_applications: [:logger]]
end
