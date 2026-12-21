defmodule BooksAPI.BooksTest do
  use ExUnit.Case, async: false

  alias BooksAPI.Books
  alias BooksAPI.Repo

  setup do
    db = Path.join(System.tmp_dir!(), "books_test_#{System.unique_integer([:positive])}.db")
    server = Module.concat(["BooksAPI.TestRepo", Integer.to_string(System.unique_integer([:positive]))])
    start_supervised!(%{id: server, start: {Repo, :start_link, [[db_path: db, name: server]]}, type: :worker})
    {:ok, server: server}
  end

  test "create and get", %{server: server} do
    assert {:ok, book} =
             Books.create(%{"title" => "Dune", "author" => "Frank Herbert", "year" => 1965, "isbn" => "9780441172719"}, server)

    assert book.title == "Dune"
    assert book.author == "Frank Herbert"
    assert book.year == 1965
    assert book.isbn == "9780441172719"
    assert is_integer(book.id)
    assert {:ok, fetched} = Books.get(book.id, server)
    assert fetched == book
  end

  test "create requires title and author", %{server: server} do
    assert {:error, errors} = Books.create(%{"author" => "X"}, server)
    assert Map.has_key?(errors, "title")
    assert {:error, errors} = Books.create(%{"title" => "  ", "author" => ""}, server)
    assert Map.has_key?(errors, "title") and Map.has_key?(errors, "author")
  end

  test "create rejects non-integer year and non-string isbn", %{server: server} do
    assert {:error, errors} = Books.create(%{"title" => "T", "author" => "A", "year" => "1965"}, server)
    assert Map.has_key?(errors, "year")
    assert {:error, errors} = Books.create(%{"title" => "T", "author" => "A", "isbn" => 123}, server)
    assert Map.has_key?(errors, "isbn")
  end

  test "list and case-insensitive author substring filter", %{server: server} do
    {:ok, _} = Books.create(%{"title" => "Dune", "author" => "Frank Herbert"}, server)
    {:ok, _} = Books.create(%{"title" => "The Left Hand of Darkness", "author" => "Ursula K. Le Guin"}, server)
    {:ok, _} = Books.create(%{"title" => "100% Accredited", "author" => "100% Accredited Author"}, server)

    assert length(Books.list(server)) == 3
    assert [%{author: "Ursula K. Le Guin"}] = Books.list_by_author("le guin", server)
    assert [%{title: "Dune"}] = Books.list_by_author("FRANK", server)
    # LIKE metacharacters are escaped: "%" matches only a literal %
    assert [%{author: "100% Accredited Author"}] = Books.list_by_author("%", server)
  end

  test "update keeps omitted fields and explicit null clears", %{server: server} do
    {:ok, book} = Books.create(%{"title" => "Old", "author" => "Auth", "year" => 2000, "isbn" => "111"}, server)

    assert {:ok, updated} = Books.update(book.id, %{"title" => "New", "author" => "Auth2"}, server)
    assert updated.title == "New" and updated.year == 2000 and updated.isbn == "111"

    assert {:ok, cleared} = Books.update(book.id, %{"title" => "New", "author" => "Auth2", "year" => nil, "isbn" => nil}, server)
    assert cleared.year == nil and cleared.isbn == nil

    assert {:error, _} = Books.update(book.id, %{"title" => "Only"}, server)
    assert Books.update(999_999, %{"title" => "T", "author" => "A"}, server) == :not_found
  end

  test "delete and get of missing book", %{server: server} do
    {:ok, book} = Books.create(%{"title" => "T", "author" => "A"}, server)
    assert Books.delete(book.id, server) == :ok
    assert Books.get(book.id, server) == :not_found
    assert Books.delete(book.id, server) == :not_found
  end
end
