defmodule BookApi.StoreTest do
  use ExUnit.Case, async: false

  alias BookApi.Book
  alias BookApi.Store
  alias BookApi.StoreCase

  setup do
    StoreCase.start_fresh_store()
    :ok
  end

  defp params(title, author, year \\ nil, isbn \\ nil) do
    %{title: title, author: author, year: year, isbn: isbn}
  end

  test "create_book/1 stores a book and returns it with id and timestamps" do
    assert {:ok, book} =
             Store.create_book(params("Snow Crash", "Neal Stephenson", 1992, "978-0553380958"))

    assert %Book{
             id: 1,
             title: "Snow Crash",
             author: "Neal Stephenson",
             year: 1992,
             isbn: "978-0553380958"
           } = book

    assert is_binary(book.inserted_at)
    assert is_binary(book.updated_at)
  end

  test "create_book/1 accepts missing optional fields" do
    assert {:ok, book} = Store.create_book(%{title: "T", author: "A"})
    assert book.year == nil
    assert book.isbn == nil
  end

  test "get_book/1 returns not_found for unknown ids" do
    assert Store.get_book(42) == {:error, :not_found}
  end

  test "list_books/0 returns books in id order" do
    {:ok, _} = Store.create_book(params("A", "Zoe Zephyr"))
    {:ok, _} = Store.create_book(params("B", "Adam Ant"))

    assert {:ok, [%Book{id: 1, title: "A"}, %Book{id: 2, title: "B"}]} = Store.list_books()
  end

  test "list_books/1 filters by author, case-insensitively and by substring" do
    {:ok, _} = Store.create_book(params("Murder on the Orient Express", "Agatha Christie"))
    {:ok, _} = Store.create_book(params("The Picture of Dorian Gray", "Oscar Wilde"))

    assert {:ok, [%Book{title: "Murder on the Orient Express"}]} = Store.list_books("christie")
    assert {:ok, []} = Store.list_books("nobody")
  end

  test "list_books/1 escapes LIKE wildcards so filters match literally" do
    {:ok, _} = Store.create_book(params("Book One", "Alice Normal"))
    {:ok, _} = Store.create_book(params("Book Two", "Bob"))

    # A naive LIKE filter would treat "%" as "match anything"; here it must
    # match a literal percent sign, which no author contains.
    assert {:ok, []} = Store.list_books("%")
    assert {:ok, [%Book{title: "Book One"}]} = Store.list_books("alice")
  end

  test "update_book/2 changes only the given fields" do
    {:ok, book} = Store.create_book(params("Old Title", "Author One", 2000, "111"))

    assert {:ok, updated} = Store.update_book(book.id, %{title: "New Title"})

    assert updated.title == "New Title"
    assert updated.author == "Author One"
    assert updated.year == 2000
    assert updated.isbn == "111"
    assert updated.updated_at >= book.updated_at
  end

  test "update_book/2 can clear optional fields with nil" do
    {:ok, book} = Store.create_book(params("T", "A", 1999, "222"))

    assert {:ok, updated} = Store.update_book(book.id, %{year: nil, isbn: nil})
    assert updated.year == nil
    assert updated.isbn == nil
  end

  test "update_book/2 returns not_found for unknown ids" do
    assert Store.update_book(999, %{title: "X"}) == {:error, :not_found}
  end

  test "delete_book/1 removes the book" do
    {:ok, book} = Store.create_book(params("T", "A"))

    assert Store.delete_book(book.id) == :ok
    assert Store.get_book(book.id) == {:error, :not_found}
  end

  test "delete_book/1 returns not_found for unknown ids" do
    assert Store.delete_book(999) == {:error, :not_found}
  end

  test "ping/0 verifies the database connection" do
    assert Store.ping() == :ok
  end
end
