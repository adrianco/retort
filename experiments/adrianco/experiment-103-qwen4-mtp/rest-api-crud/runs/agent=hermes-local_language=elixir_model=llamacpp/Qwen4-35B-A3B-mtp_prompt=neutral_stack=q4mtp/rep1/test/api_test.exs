defmodule BooksAPI.ApiTest do
  @moduledoc """
  End-to-end tests: a real Bandit server on an ephemeral port, driven with
  raw HTTP/1.0 requests over `:gen_tcp` (no HTTP client dependency).
  """

  use ExUnit.Case, async: false

  alias BooksAPI.Repo
  alias BooksAPI.Router
  alias BooksAPI.TestHelpers

  setup do
    db_path = TestHelpers.unique_db_path()
    start_supervised!({Repo, db_path: db_path})
    on_exit(fn -> File.rm(db_path) end)

    port = TestHelpers.free_port()

    start_supervised!(%{
      id: :http,
      start: {Bandit, :start_link, [[plug: Router, port: port]]}
    })

    %{port: port}
  end

  defp post_book(port, attrs) do
    TestHelpers.http_request(port, :post, "/books", Jason.encode!(attrs))
  end

  test "health check responds over real HTTP", %{port: port} do
    resp = TestHelpers.http_request(port, :get, "/health")

    assert resp.status == 200
    assert Jason.decode!(resp.body) == %{"status" => "ok"}
  end

  test "full CRUD lifecycle over real HTTP", %{port: port} do
    # Create
    resp =
      post_book(port, %{
        "title" => "Structure and Interpretation of Computer Programs",
        "author" => "Abelson and Sussman",
        "year" => 1985,
        "isbn" => "978-0262510875"
      })

    assert resp.status == 201
    created = Jason.decode!(resp.body)
    assert created["title"] == "Structure and Interpretation of Computer Programs"
    assert created["author"] == "Abelson and Sussman"
    assert created["year"] == 1985
    assert created["isbn"] == "978-0262510875"
    id = created["id"]
    assert is_integer(id)

    # A second book by a different author, for filtering.
    resp = post_book(port, %{"title" => "Elixir in Action", "author" => "Saša Jurić"})
    assert resp.status == 201
    second = Jason.decode!(resp.body)

    # List all
    resp = TestHelpers.http_request(port, :get, "/books")
    assert resp.status == 200
    books = Jason.decode!(resp.body)
    assert length(books) == 2
    assert Enum.map(books, & &1["id"]) == [id, second["id"]]

    # Filter by author (case-insensitive substring)
    resp = TestHelpers.http_request(port, :get, "/books?author=juri%C4%87")
    assert resp.status == 200
    assert [filtered] = Jason.decode!(resp.body)
    assert filtered["id"] == second["id"]

    resp = TestHelpers.http_request(port, :get, "/books?author=ABELSON")
    assert resp.status == 200
    assert [filtered] = Jason.decode!(resp.body)
    assert filtered["id"] == id

    # Get one
    resp = TestHelpers.http_request(port, :get, "/books/#{id}")
    assert resp.status == 200
    assert Jason.decode!(resp.body)["isbn"] == "978-0262510875"

    # Update (partial)
    resp =
      TestHelpers.http_request(
        port,
        :put,
        "/books/#{id}",
        Jason.encode!(%{"year" => 1996})
      )

    assert resp.status == 200
    updated = Jason.decode!(resp.body)
    assert updated["year"] == 1996
    assert updated["title"] == "Structure and Interpretation of Computer Programs"

    # Delete
    resp = TestHelpers.http_request(port, :delete, "/books/#{id}")
    assert resp.status == 204
    assert resp.body == ""

    # Gone
    resp = TestHelpers.http_request(port, :get, "/books/#{id}")
    assert resp.status == 404

    resp = TestHelpers.http_request(port, :get, "/books")
    assert Jason.decode!(resp.body) |> length() == 1
  end

  test "validation and error paths over real HTTP", %{port: port} do
    # Missing title
    resp = post_book(port, %{"author" => "Someone"})
    assert resp.status == 400
    assert Jason.decode!(resp.body) == %{"error" => "title is required"}

    # Missing author
    resp = post_book(port, %{"title" => "Someone Else"})
    assert resp.status == 400
    assert Jason.decode!(resp.body) == %{"error" => "author is required"}

    # Malformed JSON
    resp = TestHelpers.http_request(port, :post, "/books", "{oops")
    assert resp.status == 400

    # Unknown book
    resp = TestHelpers.http_request(port, :get, "/books/999999")
    assert resp.status == 404

    resp = TestHelpers.http_request(port, :put, "/books/999999", Jason.encode!(%{"title" => "x"}))
    assert resp.status == 404

    resp = TestHelpers.http_request(port, :delete, "/books/999999")
    assert resp.status == 404

    # Unknown route
    resp = TestHelpers.http_request(port, :get, "/does-not-exist")
    assert resp.status == 404
  end

  test "a second server on the same database sees the same data", %{port: port} do
    resp = post_book(port, %{"title" => "Persistent", "author" => "Jane Doe"})
    assert resp.status == 201

    # Boot another Bandit instance (different port) against the same Repo/db.
    other_port = TestHelpers.free_port()

    start_supervised!(%{
      id: :http2,
      start: {Bandit, :start_link, [[plug: Router, port: other_port]]}
    })

    resp = TestHelpers.http_request(other_port, :get, "/books")
    assert resp.status == 200
    assert [book] = Jason.decode!(resp.body)
    assert book["title"] == "Persistent"
  end
end
