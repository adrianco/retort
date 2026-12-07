defmodule BooksAPI.RouterTest do
  @moduledoc """
  Router-level tests exercising the full Plug pipeline (routing, JSON body
  parsing, validation, status codes) via `Plug.Test` conns.
  """

  use ExUnit.Case, async: false

  # NOTE: `use Plug.Test` is deprecated in Plug 1.20; import instead.
  import Plug.Test
  import Plug.Conn

  alias BooksAPI.Repo
  alias BooksAPI.Router
  alias BooksAPI.TestHelpers

  setup do
    db_path = TestHelpers.unique_db_path()
    start_supervised!({Repo, db_path: db_path})
    on_exit(fn -> File.rm(db_path) end)
    :ok
  end

  defp call(conn, opts \\ []) do
    Router.call(conn, Router.init(opts))
  end

  defp json_conn(method, path, params) do
    conn(method, path, Jason.encode!(params))
    |> put_req_header("content-type", "application/json")
  end

  defp decoded_body(conn) do
    assert get_resp_header(conn, "content-type")
           |> hd()
           |> String.starts_with?("application/json")

    Jason.decode!(conn.resp_body)
  end

  describe "GET /health" do
    test "returns 200 with ok status" do
      conn = conn(:get, "/health") |> call()

      assert conn.status == 200
      assert decoded_body(conn) == %{"status" => "ok"}
    end
  end

  describe "POST /books" do
    test "creates a book and returns 201 with a Location header" do
      conn =
        json_conn(:post, "/books", %{
          "title" => "Working with Elixir",
          "author" => "Jane Doe",
          "year" => 2023,
          "isbn" => "978-0-00-000000-0"
        })
        |> call()

      assert conn.status == 201
      body = decoded_body(conn)

      assert body["id"] > 0
      assert body["title"] == "Working with Elixir"
      assert body["author"] == "Jane Doe"
      assert body["year"] == 2023
      assert body["isbn"] == "978-0-00-000000-0"
      assert [location] = get_resp_header(conn, "location")
      assert location == "/books/#{body["id"]}"
    end

    test "accepts a minimal payload (title + author only)" do
      conn = json_conn(:post, "/books", %{"title" => "Minimal", "author" => "Someone"}) |> call()

      assert conn.status == 201
      body = decoded_body(conn)
      assert body["year"] == nil
      assert body["isbn"] == nil
    end

    test "returns 400 when title is missing" do
      conn = json_conn(:post, "/books", %{"author" => "Jane Doe"}) |> call()

      assert conn.status == 400
      assert decoded_body(conn) == %{"error" => "title is required"}
    end

    test "returns 400 when author is missing" do
      conn = json_conn(:post, "/books", %{"title" => "No Author"}) |> call()

      assert conn.status == 400
      assert decoded_body(conn) == %{"error" => "author is required"}
    end

    test "returns 400 for a malformed JSON body" do
      conn =
        conn(:post, "/books", "{not json")
        |> put_req_header("content-type", "application/json")
        |> call()

      assert conn.status == 400
      assert %{"error" => message} = decoded_body(conn)
      assert message =~ "JSON"
    end

    test "returns 400 for a JSON body that is not an object" do
      conn =
        conn(:post, "/books", "[1, 2, 3]")
        |> put_req_header("content-type", "application/json")
        |> call()

      assert conn.status == 400
    end

    test "parses a JSON body even without a content-type header" do
      conn =
        conn(:post, "/books", Jason.encode!(%{"title" => "No CT", "author" => "Jane"}))
        |> call()

      assert conn.status == 201
    end
  end

  describe "GET /books" do
    setup do
      {:ok, _} =
        BooksAPI.Books.create_book(%{"title" => "Erlang Stories", "author" => "Alice A"})

      {:ok, _} =
        BooksAPI.Books.create_book(%{"title" => "Elixir Stories", "author" => "Bob B"})

      :ok
    end

    test "lists all books as a JSON array" do
      conn = conn(:get, "/books") |> call()

      assert conn.status == 200
      body = decoded_body(conn)
      assert is_list(body)
      assert length(body) == 2
      assert Enum.map(body, & &1["title"]) == ["Erlang Stories", "Elixir Stories"]
    end

    test "filters by ?author= case-insensitively" do
      conn = conn(:get, "/books?author=alice") |> call()

      assert conn.status == 200
      body = decoded_body(conn)
      assert length(body) == 1
      assert hd(body)["title"] == "Erlang Stories"
    end

    test "matches author substrings" do
      conn = conn(:get, "/books?author=ob") |> call()
      body = decoded_body(conn)
      assert length(body) == 1
      assert hd(body)["title"] == "Elixir Stories"
    end

    test "empty result set is an empty array" do
      conn = conn(:get, "/books?author=nobody") |> call()

      assert conn.status == 200
      assert decoded_body(conn) == []
    end
  end

  describe "GET /books/:id" do
    test "returns the book" do
      {:ok, created} = BooksAPI.Books.create_book(%{"title" => "Found", "author" => "Jane"})
      conn = conn(:get, "/books/#{created.id}") |> call()

      assert conn.status == 200
      assert decoded_body(conn)["title"] == "Found"
    end

    test "returns 404 for a missing book" do
      conn = conn(:get, "/books/424242") |> call()

      assert conn.status == 404
      assert decoded_body(conn) == %{"error" => "book not found"}
    end

    test "returns 404 for a non-numeric id" do
      conn = conn(:get, "/books/not-a-number") |> call()
      assert conn.status == 404
    end
  end

  describe "PUT /books/:id" do
    test "updates a book and returns 200" do
      {:ok, created} =
        BooksAPI.Books.create_book(%{"title" => "Old", "author" => "Jane", "year" => 2000})

      conn =
        json_conn(:put, "/books/#{created.id}", %{
          "title" => "New",
          "author" => "Jane",
          "year" => 2001
        })
        |> call()

      assert conn.status == 200
      body = decoded_body(conn)
      assert body["title"] == "New"
      assert body["year"] == 2001
      assert body["author"] == "Jane"
    end

    test "supports partial updates" do
      {:ok, created} =
        BooksAPI.Books.create_book(%{"title" => "Old", "author" => "Jane", "isbn" => "123"})

      conn = json_conn(:put, "/books/#{created.id}", %{"title" => "Only Title"}) |> call()

      assert conn.status == 200
      body = decoded_body(conn)
      assert body["title"] == "Only Title"
      assert body["author"] == "Jane"
      assert body["isbn"] == "123"
    end

    test "returns 404 for a missing book" do
      conn = json_conn(:put, "/books/424242", %{"title" => "x"}) |> call()

      assert conn.status == 404
      assert decoded_body(conn) == %{"error" => "book not found"}
    end

    test "returns 400 when validation fails on the merged book" do
      {:ok, created} = BooksAPI.Books.create_book(%{"title" => "Old", "author" => "Jane"})
      conn = json_conn(:put, "/books/#{created.id}", %{"author" => "  "}) |> call()

      assert conn.status == 400
      assert decoded_body(conn) == %{"error" => "author is required"}
    end
  end

  describe "DELETE /books/:id" do
    test "deletes a book and returns 204" do
      {:ok, created} = BooksAPI.Books.create_book(%{"title" => "Doomed", "author" => "Jane"})
      conn = conn(:delete, "/books/#{created.id}") |> call()

      assert conn.status == 204
      assert conn.resp_body == ""

      # Gone afterwards.
      assert (conn(:get, "/books/#{created.id}") |> call()).status == 404
    end

    test "returns 404 for a missing book" do
      conn = conn(:delete, "/books/424242") |> call()

      assert conn.status == 404
      assert decoded_body(conn) == %{"error" => "book not found"}
    end
  end

  describe "unknown routes" do
    test "return a JSON 404" do
      conn = conn(:get, "/nope") |> call()

      assert conn.status == 404
      assert decoded_body(conn) == %{"error" => "not found"}
    end

    test "wrong method on a known path returns 404" do
      conn = conn(:patch, "/books", "") |> call()
      assert conn.status == 404
    end
  end
end
