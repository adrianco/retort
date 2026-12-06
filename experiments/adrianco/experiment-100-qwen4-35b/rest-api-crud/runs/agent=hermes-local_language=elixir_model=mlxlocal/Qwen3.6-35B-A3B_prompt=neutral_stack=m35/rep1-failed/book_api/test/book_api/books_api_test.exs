defmodule BookApi.BooksApiTest do
  use ExUnit.Case
  import Plug.Test

  @opts BookApi.BooksApi.init([])

  # Helper to create a book via the API
  defp create_book(attrs) do
    body =
      attrs
      |> Enum.into(%{})
      |> Jason.encode!()

    conn(:post, "/books", body)
    |> Plug.Conn.put_req_header("content-type", "application/json")
    |> BookApi.BooksApi.call(@opts)
  end

  # Helper to get a book via the API
  defp get_book(id) do
    conn(:get, "/books/#{id}")
    |> BookApi.BooksApi.call(@opts)
  end

  # Helper to update a book via the API
  defp update_book(id, attrs) do
    body =
      attrs
      |> Enum.into(%{})
      |> Jason.encode!()

    conn(:put, "/books/#{id}", body)
    |> Plug.Conn.put_req_header("content-type", "application/json")
    |> BookApi.BooksApi.call(@opts)
  end

  # Helper to delete a book via the API
  defp delete_book(id) do
    conn(:delete, "/books/#{id}")
    |> BookApi.BooksApi.call(@opts)
  end

  # Helper to list books via the API
  defp list_books(author \\ nil) do
    path = if author, do: "/books?author=#{author}", else: "/books"
    conn(:get, path)
    |> BookApi.BooksApi.call(@opts)
  end

  setup do
    # Ensure the DB is migrated
    Ecto.Adapters.SQLite3.storage_up(BookApi.Repo.config())
    Ecto.Migrator.run(BookApi.Repo, migrations_path(), :up, all: true)
    Ecto.Adapters.SQL.query!(BookApi.Repo, "DELETE FROM books", [])

    :ok
  end

  defp migrations_path do
    Path.join([__DIR__, "../../priv/repo/migrations"])
  end

  test "health check returns ok" do
    conn = conn(:get, "/health") |> BookApi.BooksApi.call(@opts)
    assert conn.status == 200
    assert conn.resp_body =~ "\"status\""
    assert Jason.decode!(conn.resp_body)["status"] == "ok"
  end

  test "POST /books creates a book with valid data" do
    conn = create_book(%{title: "The Great Gatsby", author: "F. Scott Fitzgerald", year: 1925, isbn: "978-0743273565"})
    assert conn.status == 201
    body = Jason.decode!(conn.resp_body)
    assert body["book"]["title"] == "The Great Gatsby"
    assert body["book"]["author"] == "F. Scott Fitzgerald"
    assert body["book"]["year"] == 1925
  end

  test "POST /books returns 422 when title is missing" do
    conn = create_book(%{author: "Unknown", year: 2000})
    assert conn.status == 422
    body = Jason.decode!(conn.resp_body)
    assert body["errors"]["title"]
  end

  test "POST /books returns 422 when author is missing" do
    conn = create_book(%{title: "Some Book", year: 2000})
    assert conn.status == 422
    body = Jason.decode!(conn.resp_body)
    assert body["errors"]["author"]
  end

  test "GET /books lists all books" do
    create_book(%{title: "Book One", author: "Author A"})
    create_book(%{title: "Book Two", author: "Author B"})

    conn = list_books()
    assert conn.status == 200
    body = Jason.decode!(conn.resp_body)
    assert length(body["books"]) == 2
  end

  test "GET /books?author= filters by author" do
    create_book(%{title: "Book One", author: "Author A"})
    create_book(%{title: "Book Two", author: "Author A"})
    create_book(%{title: "Book Three", author: "Author B"})

    conn = list_books("Author A")
    assert conn.status == 200
    body = Jason.decode!(conn.resp_body)
    assert length(body["books"]) == 2
    for book <- body["books"], do: assert(book["author"] == "Author A")
  end

  test "GET /books/:id returns a book" do
    {:ok, book} = BookApi.Books.BookRepo.create(%{title: "Test Book", author: "Test Author"})
    conn = get_book(book.id)
    assert conn.status == 200
    body = Jason.decode!(conn.resp_body)
    assert body["book"]["title"] == "Test Book"
  end

  test "GET /books/:id returns 404 for non-existing book" do
    conn = get_book(999)
    assert conn.status == 404
    body = Jason.decode!(conn.resp_body)
    assert body["error"] == "Book not found"
  end

  test "PUT /books/:id updates a book" do
    {:ok, book} = BookApi.Books.BookRepo.create(%{title: "Old Title", author: "Old Author"})
    conn = update_book(book.id, %{title: "New Title"})
    assert conn.status == 200
    body = Jason.decode!(conn.resp_body)
    assert body["book"]["title"] == "New Title"
    assert body["book"]["author"] == "Old Author"
  end

  test "PUT /books/:id returns 422 for invalid data" do
    {:ok, book} = BookApi.Books.BookRepo.create(%{title: "Old Title", author: "Old Author"})
    conn = update_book(book.id, %{title: ""})
    assert conn.status == 422
  end

  test "DELETE /books/:id deletes a book" do
    {:ok, book} = BookApi.Books.BookRepo.create(%{title: "To Delete", author: "Author"})
    conn = delete_book(book.id)
    assert conn.status == 200
    body = Jason.decode!(conn.resp_body)
    assert body["book"]["id"] == book.id

    # Verify it's gone
    conn2 = get_book(book.id)
    assert conn2.status == 404
  end

  test "DELETE /books/:id returns 404 for non-existing book" do
    conn = delete_book(999)
    assert conn.status == 404
  end

  test "unknown route returns 404" do
    conn = conn(:get, "/unknown") |> BookApi.BooksApi.call(@opts)
    assert conn.status == 404
  end
end
