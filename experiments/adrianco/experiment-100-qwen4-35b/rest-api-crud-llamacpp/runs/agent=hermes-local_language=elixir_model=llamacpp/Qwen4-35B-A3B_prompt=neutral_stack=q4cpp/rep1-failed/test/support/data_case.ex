defmodule BookApi.DataCase do
  @moduledoc """
  Reusable ExUnit case for the book API test suite.

  All tests share a single in-memory database (owned by `BookApi.Repo`),
  so each test starts from an empty `books` table to stay isolated.
  Tests must therefore run synchronously (`async: false`).
  """

  def __using__(_opts) do
    quote do
      use ExUnit.Case, async: false

      # Truncate the books table before every test.
      setup do
        BookApi.Repo.reset_books()
        :ok
      end
    end
  end
end