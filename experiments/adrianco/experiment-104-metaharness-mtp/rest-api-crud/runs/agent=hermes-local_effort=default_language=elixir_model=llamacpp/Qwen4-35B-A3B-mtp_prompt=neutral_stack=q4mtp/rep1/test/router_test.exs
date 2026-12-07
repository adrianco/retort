defmodule BooksAPI.RouterTest do
  @moduledoc """
  Router-level tests using Plug.Test: status codes, JSON shapes, query
  filtering, and error handling without opening a socket.
  """

  use ExUnit.Case, async: false

  import Plug.Test
  import Plug.Conn

  alias BooksAPI.Repo

  setup do
    Repo.reset()
    :ok
  end

  defp call(conn), do: BooksAPI.Router.call(conn, BooksAPI.Router.init([]))

  defp json_conn(method, path, params) do
    conn(method, path, Jason.encode!(params))
    |> put_req_header("content-type", "application/json")
  end

  defp decoded_body(conn) do
    assert conn.resp_body != ""
    Jason.decode!(conn.resp_body)
  end

  describe "GET /health" do
    test "returns 200 with a JSON status" do
      conn = call(conn(:get, "/health"))
      assert conn.status == 200
      assert [content_type] = get_resp_header(conn, "content-type")
      assert content_type =~ "application/json"
      assert decoded_body(conn) == %{"status" => "ok"}
    end
  end

  describe "POST /books" do
    test "creates a book and returns 201 with the stored record" do
      conn =
        call(
          json_conn(:post, "/books", %{
            "title" => "Neuromancer",
            "author" => "William Gibson",
            "year" => 1984,
            "isbn" => "978-0441569526"
          })
        )

      assert conn.status == 201
      body = decoded_body(conn)
      assert body["id"] > 0
      assert body["title"] == "Neuromancer"
      assert body["author"] == "William Gibson"
      assert body["year"] == 1984
    end

    test "returns 400 when title is missing" do
      conn = call(json_conn(:post, "/books", %{"author" => "William Gibson"}))
      assert conn.status == 400
      assert %{"error" => message} = decoded_body(conn)
      assert message =~ "title"
    end

    test "returns 400 when author is missing" do
      conn = call(json_conn(:post, "/books", %{"title" => "Neuromancer"}))
      assert conn.status == 400
      assert %{"error" => message} = decoded_body(conn)
      assert message =~ "author"
    end

    test "returns 400 on a malformed JSON body" do
      conn = call(conn(:post, "/books", "{not json"))
      assert conn.status == 400
      assert %{"error" => _message} = decoded_body(conn)
    end
  end

  describe "GET /books" do
    setup do
      call(json_conn(:post, "/books", %{"title" => "Dune", "author" => "Frank Herbert"}))
      call(json_conn(:post, "/books", %{"title" => "Solaris", "author" => "Stanislaw Lem"}))
      :ok
    end

    test "lists all books" do
      conn = call(conn(:get, "/books"))
      assert conn.status == 200
      body = decoded_body(conn)
      assert length(body) == 2
      assert Enum.map(body, & &1["title"]) == ["Dune", "Solaris"]
    end

    test "filters by author (case-insensitive substring)" do
      conn = call(conn(:get, "/books?author=herbert"))
      assert conn.status == 200
      body = decoded_body(conn)
      assert length(body) == 1
      assert hd(body)["title"] == "Dune"
    end

    test "author filter with no matches returns an empty list" do
      conn = call(conn(:get, "/books?author=nobody"))
      assert conn.status == 200
      assert decoded_body(conn) == []
    end
  end

  describe "GET /books/:id" do
    test "returns the book" do
      create = call(json_conn(:post, "/books", %{"title" => "SBMMN", "author" => "Iain M. Banks"}))
      id = decoded_body(create)["id"]

      conn = call(conn(:get, "/books/#{id}"))
      assert conn.status == 200
      assert decoded_body(conn)["title"] == "SBMMN"
    end

    test "returns 404 for unknown ids" do
      conn = call(conn(:get, "/books/999999"))
      assert conn.status == 404
      assert %{"error" => _message} = decoded_body(conn)
    end

    test "returns 404 for non-numeric ids" do
      conn = call(conn(:get, "/books/abc"))
      assert conn.status == 404
    end
  end

  describe "PUT /books/:id" do
    setup do
      create = call(json_conn(:post, "/books", %{
        "title" => "Hyperion",
        "author" => "Dan Simmons",
        "year" => 1989,
        "isbn" => "978-0553283686"
      }))

      %{id: decoded_body(create)["id"]}
    end

    test "updates and returns the book with 200", %{id: id} do
      conn = call(json_conn(:put, "/books/#{id}", %{"title" => "Hyperion (Revised)"}))
      assert conn.status == 200
      body = decoded_body(conn)
      assert body["title"] == "Hyperion (Revised)"
      assert body["author"] == "Dan Simmons"
      assert body["year"] == 1989
    end

    test "returns 404 for unknown ids", %{id: _id} do
      conn = call(json_conn(:put, "/books/999999", %{"title" => "Ghost"}))
      assert conn.status == 404
    end

    test "returns 400 when the update would blank a required field", %{id: id} do
      conn = call(json_conn(:put, "/books/#{id}", %{"title" => "  "}))
      assert conn.status == 400
      assert %{"error" => message} = decoded_body(conn)
      assert message =~ "title"
    end
  end

  describe "DELETE /books/:id" do
    test "deletes with 204 and the book is gone afterwards" do
      create = call(json_conn(:post, "/books", %{"title" => "Ender's Game", "author" => "Orson Scott Card"}))
      id = decoded_body(create)["id"]

      conn = call(conn(:delete, "/books/#{id}"))
      assert conn.status == 204
      assert conn.resp_body == ""

      assert call(conn(:get, "/books/#{id}")).status == 404
    end

    test "returns 404 for unknown ids" do
      conn = call(conn(:delete, "/books/999999"))
      assert conn.status == 404
    end
  end

  test "unknown routes return a JSON 404" do
    conn = call(conn(:get, "/nope"))
    assert conn.status == 404
    assert %{"error" => _message} = decoded_body(conn)
  end
end