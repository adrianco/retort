defmodule BooksApi.BooksTest do
  use ExUnit.Case, async: false

  alias BooksApi.Books

  setup do
    :ok = BooksApi.Repo.reset()
    :ok
  end

  test "create returns a book with generated id" do
    assert {:ok, book} =
             Books.create(%{
               "title" => "Dune",
               "author" => "Frank Herbert",
               "year" => 1965,
               "isbn" => "978-0-441-17271-9"
             })

    assert book.id > 0
    assert book.title == "Dune"
    assert book.author == "Frank Herbert"
    assert book.year == 1965
    assert book.isbn == "978-0-441-17271-9"
  end

  test "create allows omitted year and isbn" do
    assert {:ok, book} = Books.create(%{"title" => "Dune", "author" => "Frank Herbert"})
    assert book.year == nil
    assert book.isbn == nil
  end

  test "create requires title and author" do
    assert {:error, {:validation, _}} = Books.create(%{"author" => "X"})
    assert {:error, {:validation, _}} = Books.create(%{"title" => "X"})
    assert {:error, {:validation, _}} = Books.create(%{"title" => "  ", "author" => "X"})
    assert {:error, {:validation, _}} = Books.create(%{"title" => "X", "author" => ""})
  end

  test "create rejects non-integer year" do
    assert {:error, {:validation, _}} =
             Books.create(%{"title" => "X", "author" => "Y", "year" => "1965"})
  end

  test "list and author filter is case-insensitive substring" do
    {:ok, _} = Books.create(%{"title" => "Dune", "author" => "Frank Herbert"})

    {:ok, _} =
      Books.create(%{"title" => "The Left Hand of Darkness", "author" => "Ursula K. Le Guin"})

    assert {:ok, all} = Books.list()
    assert length(all) == 2
    assert {:ok, [dune]} = Books.list("frank")
    assert dune.title == "Dune"
    assert {:ok, []} = Books.list("Nobody")
  end

  test "get by id and not_found" do
    {:ok, book} = Books.create(%{"title" => "Dune", "author" => "Frank Herbert"})
    assert {:ok, ^book} = Books.get(book.id)
    assert {:error, :not_found} = Books.get(999_999)
  end

  test "update keeps omitted fields, clears explicit nil, validates required" do
    {:ok, book} =
      Books.create(%{
        "title" => "Dune",
        "author" => "Frank Herbert",
        "year" => 1965,
        "isbn" => "111"
      })

    assert {:ok, updated} = Books.update(book.id, %{"title" => "Dune Messiah"})
    assert updated.title == "Dune Messiah"
    assert updated.author == "Frank Herbert"
    assert updated.year == 1965

    assert {:ok, cleared} = Books.update(book.id, %{"year" => nil, "isbn" => nil})
    assert cleared.year == nil
    assert cleared.isbn == nil

    assert {:error, {:validation, _}} = Books.update(book.id, %{"title" => ""})
    assert {:error, :not_found} = Books.update(999_999, %{"title" => "X"})
  end

  test "delete removes and reports not_found on second delete" do
    {:ok, book} = Books.create(%{"title" => "Dune", "author" => "Frank Herbert"})
    assert :ok = Books.delete(book.id)
    assert {:error, :not_found} = Books.get(book.id)
    assert {:error, :not_found} = Books.delete(book.id)
  end
end
