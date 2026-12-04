defmodule BookApi.StoreTest do
  use ExUnit.Case, async: true

  alias BookApi.{Book, Store}

  setup do
    name = :"store_#{System.unique_integer([:positive])}"
    start_supervised!({Store, name: name, database: ":memory:"})
    {:ok, store: name}
  end

  defp book(attrs \\ %{}) do
    {:ok, b} =
      Book.build(
        Map.merge(
          %{
            "title" => "Dune",
            "author" => "Frank Herbert",
            "year" => 1965,
            "isbn" => "9780441013593"
          },
          attrs
        )
      )

    b
  end

  test "create assigns an id and round-trips through get", %{store: s} do
    {:ok, created} = Store.create(book(), s)
    assert is_integer(created.id)
    assert {:ok, fetched} = Store.get(created.id, s)
    assert fetched == created
    assert fetched.title == "Dune"
    assert fetched.year == 1965
  end

  test "get returns not_found for missing id", %{store: s} do
    assert {:error, :not_found} = Store.get(999, s)
  end

  test "list returns all books and filters by author", %{store: s} do
    {:ok, _} = Store.create(book(), s)
    {:ok, _} = Store.create(book(%{"title" => "Emma", "author" => "Jane Austen"}), s)
    {:ok, _} = Store.create(book(%{"title" => "Dune Messiah"}), s)

    {:ok, all} = Store.list([], s)
    assert length(all) == 3

    {:ok, herbert} = Store.list([author: "Frank Herbert"], s)
    assert Enum.map(herbert, & &1.title) == ["Dune", "Dune Messiah"]
  end

  test "update applies the function result atomically", %{store: s} do
    {:ok, created} = Store.create(book(), s)

    {:ok, updated} =
      Store.update(created.id, &Book.apply_params(&1, %{"title" => "Dune (Revised)"}), s)

    assert updated.title == "Dune (Revised)"
    assert updated.author == "Frank Herbert"
    assert {:ok, ^updated} = Store.get(created.id, s)
  end

  test "update propagates validation errors without changing the record", %{store: s} do
    {:ok, created} = Store.create(book(), s)

    assert {:error, %{title: "can't be blank"}} =
             Store.update(created.id, &Book.apply_params(&1, %{"title" => "  "}), s)

    assert {:ok, ^created} = Store.get(created.id, s)
  end

  test "update of missing id returns not_found", %{store: s} do
    assert {:error, :not_found} = Store.update(404, &{:ok, &1}, s)
  end

  test "delete removes the book", %{store: s} do
    {:ok, created} = Store.create(book(), s)
    assert :ok = Store.delete(created.id, s)
    assert {:error, :not_found} = Store.get(created.id, s)
    assert {:error, :not_found} = Store.delete(created.id, s)
  end

  test "ping succeeds", %{store: s} do
    assert :ok = Store.ping(s)
  end
end
