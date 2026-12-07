defmodule BooksAPI.RouterTest do
  @moduledoc """
  Integration tests exercising every endpoint through the real Plug router
  pipeline (status codes, JSON shapes, validation and error cases).
  """

  use ExUnit.Case, async: false

  import Plug.Test
  import Plug.Conn

  alias BooksAPI.Repo

  @opts BooksAPI.Router.init([])

  setup do
    :ok = Repo.reset()
    :ok
  end

  ## Helpers

  defp request(method, path, body \\ nil) do
    conn =
      if body do
        conn(method, path, body)
        |> Plug.Conn.put_req_header("content-type", "application/json")
      else
        conn(method, path)
      end

    BooksAPI.Router.call(conn, @opts)
  end

  defp json(conn), do: Jason.decode!(conn.resp_body)

  defp create_book(params) do
    conn = request(:post, "/books", Jason.encode!(params))
    assert conn.status == 201
    json(conn)
  end

  ## Health check

  test "GET /health returns ok" do
    conn = request(:get, "/health")

    assert conn.status == 200
    assert json(conn) == %{"status" => "ok"}
  end

  ## POST /books

  test "POST /books creates a book and returns 201" do
    body =
      Jason.encode!(%{
        "title" => "Dune",
        "author" => "Frank Herbert",
        "year" => 1965,
        "isbn" => "978-0441172719"
      })

    conn = request(:post, "/books", body)

    assert conn.status == 201
    assert get_resp_header(conn, "content-type") |> hd() =~ "application/json"

    result = json(conn)
    assert result["id"] > 0
    assert result["title"] == "Dune"
    assert result["author"] == "Frank Herbert"
    assert result["year"] == 1965
    assert result["isbn"] == "978-0441172719"
  end

  test "POST /books rejects a missing title with 400" do
    conn = request(:post, "/books", Jason.encode!(%{"author" => "Nobody"}))

    assert conn.status == 400
    assert json(conn)["error"] =~ "title"
  end

  test "POST /books rejects a missing author with 400" do
    conn = request(:post, "/books", Jason.encode!(%{"title" => "Something"}))

    assert conn.status == 400
    assert json(conn)["error"] =~ "author"
  end

  test "POST /books rejects invalid JSON with 400" do
    conn = request(:post, "/books", "{not json")

    assert conn.status == 400
    assert json(conn)["error"] =~ "JSON"
  end

  test "POST /books rejects an empty body with 400" do
    conn = request(:post, "/books", "")

    assert conn.status == 400
  end

  test "POST /books rejects a non-object JSON body with 400" do
    conn = request(:post, "/books", "[1, 2, 3]")

    assert conn.status == 400
    assert json(conn)["error"] =~ "object"
  end

  ## GET /books

  test "GET /books lists all books" do
    create_book(%{"title" => "A", "author" => "Alice"})
    create_book(%{"title" => "B", "author" => "Bob"})

    conn = request(:get, "/books")

    assert conn.status == 200
    assert length(json(conn)) == 2
  end

  test "GET /books?author= filters by author case-insensitively" do
    create_book(%{"title" => "A", "author" => "Alice"})
    create_book(%{"title" => "B", "author" => "Bob"})
    create_book(%{"title" => "C", "author" => "alice"})

    conn = request(:get, "/books?author=alice")

    assert conn.status == 200
    assert Enum.map(json(conn), & &1["title"]) == ["A", "C"]
  end

  test "GET /books?author= matches substrings case-insensitively" do
    create_book(%{"title" => "The Hobbit", "author" => "J.R.R. Tolkien"})

    conn = request(:get, "/books?author=tolkien")

    assert conn.status == 200
    assert Enum.map(json(conn), & &1["title"]) == ["The Hobbit"]
  end

  test "GET /books?author= with no matches returns an empty list" do
    create_book(%{"title" => "A", "author" => "Alice"})

    conn = request(:get, "/books?author=nobody")

    assert conn.status == 200
    assert json(conn) == []
  end

  ## GET /books/:id

  test "GET /books/:id returns the book" do
    created = create_book(%{"title" => "The Stranger", "author" => "Albert Camus"})

    conn = request(:get, "/books/#{created["id"]}")

    assert conn.status == 200
    assert json(conn)["title"] == "The Stranger"
  end

  test "GET /books/:id returns 404 for an unknown id" do
    conn = request(:get, "/books/999999")

    assert conn.status == 404
    assert json(conn)["error"] =~ "not found"
  end

  test "GET /books/:id returns 404 for a non-numeric id" do
    conn = request(:get, "/books/not-a-number")

    assert conn.status == 404
  end

  ## PUT /books/:id

  test "PUT /books/:id updates the book" do
    created =
      create_book(%{"title" => "The Hobbit", "author" => "J.R.R. Tolkien", "year" => 1937})

    conn =
      request(:put, "/books/#{created["id"]}", Jason.encode!(%{"year" => 1966}))

    assert conn.status == 200

    result = json(conn)
    assert result["title"] == "The Hobbit"
    assert result["year"] == 1966
  end

  test "PUT /books/:id returns 404 for an unknown id" do
    conn = request(:put, "/books/999999", Jason.encode!(%{"year" => 2000}))

    assert conn.status == 404
  end

  test "PUT /books/:id returns 400 when the update would blank the title" do
    created = create_book(%{"title" => "A", "author" => "Alice"})

    conn = request(:put, "/books/#{created["id"]}", Jason.encode!(%{"title" => "  "}))

    assert conn.status == 400
    assert json(conn)["error"] =~ "title"
  end

  ## DELETE /books/:id

  test "DELETE /books/:id returns 204 and the book is gone" do
    created = create_book(%{"title" => "A", "author" => "Alice"})

    conn = request(:delete, "/books/#{created["id"]}")
    assert conn.status == 204

    assert request(:get, "/books/#{created["id"]}").status == 404
  end

  test "DELETE /books/:id returns 404 for an unknown id" do
    conn = request(:delete, "/books/999999")

    assert conn.status == 404
  end

  ## Catch-all

  test "unknown routes return a JSON 404" do
    conn = request(:get, "/nope")

    assert conn.status == 404
    assert json(conn)["error"] =~ "not found"
  end
end
