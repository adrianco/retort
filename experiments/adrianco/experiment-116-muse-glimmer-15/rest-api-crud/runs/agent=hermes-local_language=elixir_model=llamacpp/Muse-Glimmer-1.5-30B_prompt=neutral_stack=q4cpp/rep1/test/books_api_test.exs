defmodule BooksApiTest do
  use ExUnit.Case, async: false
  import Plug.Test
  import Plug.Conn

  alias BooksApi.Books
  alias BooksApi.Repo
  alias BooksApi.Router

  setup do
    :ok = Repo.execute("DELETE FROM books")
    :ok
  end

  defp json_conn(method, path, params \\ nil) do
    body = if params, do: Jason.encode!(params), else: ""
    conn(method, path, body)
  end

  defp body_json(conn), do: Jason.decode!(conn.resp_body)

  test "GET /health" do
    conn = conn(:get, "/health") |> Router.call(Router.init([]))
    assert conn.status == 200
    assert body_json(conn) == %{"status" => "ok"}
  end

  test "POST /books creates, GET lists/filters/gets, PUT updates, DELETE removes" do
    conn = json_conn(:post, "/books", %{"title" => "The Dispossessed", "author" => "Ursula K. Le Guin", "year" => 1974, "isbn" => "9780060510817"}) |> Router.call(Router.init([]))
    assert conn.status == 201
    book = body_json(conn)
    assert book["title"] == "The Dispossessed"
    assert book["author"] == "Ursula K. Le Guin"
    assert book["year"] == 1974
    assert is_integer(book["id"])
    id = book["id"]

    conn = json_conn(:post, "/books", %{"title" => "Dune", "author" => "Frank Herbert", "year" => 1965}) |> Router.call(Router.init([]))
    assert conn.status == 201

    conn = conn(:get, "/books") |> Router.call(Router.init([]))
    assert conn.status == 200
    assert length(body_json(conn)) == 2

    conn = conn(:get, "/books?author=le%20guin") |> Router.call(Router.init([]))
    assert length(body_json(conn)) == 1
    assert hd(body_json(conn))["id"] == id

    conn = conn(:get, "/books/#{id}") |> Router.call(Router.init([]))
    assert conn.status == 200
    assert body_json(conn)["title"] == "The Dispossessed"

    conn = json_conn(:put, "/books/#{id}", %{"title" => "The Dispossessed (revised)", "author" => "Ursula K. Le Guin"}) |> Router.call(Router.init([]))
    assert conn.status == 200
    updated = body_json(conn)
    assert updated["title"] == "The Dispossessed (revised)"
    assert updated["year"] == 1974
    assert updated["isbn"] == "9780060510817"

    conn = conn(:delete, "/books/#{id}") |> Router.call(Router.init([]))
    assert conn.status == 204
    assert conn.resp_body == ""

    conn = conn(:get, "/books/#{id}") |> Router.call(Router.init([]))
    assert conn.status == 404
  end

  test "validation: title and author required, invalid JSON, not found" do
    conn = json_conn(:post, "/books", %{"author" => "Someone"}) |> Router.call(Router.init([]))
    assert conn.status == 400
    assert body_json(conn)["error"]

    conn = json_conn(:post, "/books", %{"title" => "  ", "author" => "Someone"}) |> Router.call(Router.init([]))
    assert conn.status == 400

    conn = conn(:post, "/books", "{not json") |> Router.call(Router.init([]))
    assert conn.status == 400

    conn = conn(:get, "/books/99999") |> Router.call(Router.init([]))
    assert conn.status == 404

    conn = conn(:delete, "/books/99999") |> Router.call(Router.init([]))
    assert conn.status == 404

    conn = conn(:get, "/unknown") |> Router.call(Router.init([]))
    assert conn.status == 404
  end

  test "Books unit: create, filter substring/case-insensitive, invalid year" do
    assert {:error, "title is required"} = Books.create_book(%{"author" => "A"})
    assert {:error, "year must be an integer"} = Books.create_book(%{"title" => "T", "author" => "A", "year" => "nineteen"})
    assert {:ok, %{"id" => id}} = Books.create_book(%{"title" => "T", "author" => "100% Accredited"})
    assert {:ok, [found]} = Books.list_books("%")
    assert found["id"] == id
    assert {:ok, [found2]} = Books.list_books("accredited")
    assert found2["id"] == id
  end

  test "HTTP end-to-end via Bandit on ephemeral port" do
    {:ok, socket} = :gen_tcp.listen(0, [])
    {:ok, port} = :inet.port(socket)
    :gen_tcp.close(socket)

    start_supervised!(%{id: :http_test, start: {Bandit, :start_link, [[plug: Router, port: port]]}})

    {:ok, sock} = :gen_tcp.connect(:localhost, port, [:binary, active: false], 2000)
    body = Jason.encode!(%{"title" => "HTTP Book", "author" => "Raw Socket"})
    :ok = :gen_tcp.send(sock, "POST /books HTTP/1.0\r\nContent-Type: application/json\r\nContent-Length: #{byte_size(body)}\r\nConnection: close\r\n\r\n" <> body)

    {:ok, raw} = :gen_tcp.recv(sock, 0, 5000)
    :gen_tcp.close(sock)
    assert raw =~ "201"
    assert raw =~ "HTTP Book"
  end
end
