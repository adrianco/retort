defmodule BooksAPI.HttpTest do
  @moduledoc """
  End-to-end tests over real TCP sockets. A dependency-free HTTP/1.0 client
  (`Connection: close`) keeps responses unchunked and connection-terminated,
  so no chunk decoder or HTTP client library is needed.
  """
  use ExUnit.Case, async: false

  alias BooksAPI.Repo

  setup do
    db_path =
      Path.join(System.tmp_dir!(), "books_api_http-#{System.unique_integer([:positive])}.db")

    start_supervised!({Repo, db_path: db_path})
    on_exit(fn -> File.rm(db_path) end)

    port = free_port()

    start_supervised!(%{
      id: :http,
      start: {Bandit, :start_link, [[plug: BooksAPI.Router, port: port]]}
    })

    %{port: port}
  end

  test "health check over real HTTP", %{port: port} do
    assert {:ok, %{status: 200, body: body}} = request(port, :get, "/health")
    assert Jason.decode!(body) == %{"status" => "ok"}
  end

  test "full book lifecycle over real HTTP", %{port: port} do
    # Create
    payload =
      Jason.encode!(%{
        "title" => "The Left Hand of Darkness",
        "author" => "Ursula K. Le Guin",
        "year" => 1969,
        "isbn" => "978-0441478125"
      })

    assert {:ok, %{status: 201, body: body}} = request(port, :post, "/books", payload)
    book = Jason.decode!(body)
    assert book["id"] == 1
    assert book["title"] == "The Left Hand of Darkness"
    assert book["author"] == "Ursula K. Le Guin"

    # A second book so filtering has something to exclude.
    second = Jason.encode!(%{"title" => "Dune", "author" => "Frank Herbert"})
    assert {:ok, %{status: 201}} = request(port, :post, "/books", second)

    # List
    assert {:ok, %{status: 200, body: body}} = request(port, :get, "/books")
    assert length(Jason.decode!(body)) == 2

    # Filter by author (case-insensitive substring)
    assert {:ok, %{status: 200, body: body}} = request(port, :get, "/books?author=HERBERT")
    assert [%{"title" => "Dune"}] = Jason.decode!(body)

    # Fetch one
    assert {:ok, %{status: 200, body: body}} = request(port, :get, "/books/1")
    assert Jason.decode!(body)["title"] == "The Left Hand of Darkness"

    # Update
    update =
      Jason.encode!(%{
        "title" => "Dune",
        "author" => "Frank Herbert",
        "year" => 1990,
        "isbn" => "978-0441172719"
      })

    assert {:ok, %{status: 200, body: body}} = request(port, :put, "/books/2", update)
    updated = Jason.decode!(body)
    assert updated["title"] == "Dune"
    assert updated["year"] == 1990
    assert updated["isbn"] == "978-0441172719"

    # Delete
    assert {:ok, %{status: 204, body: ""}} = request(port, :delete, "/books/2")

    # Gone
    assert {:ok, %{status: 404}} = request(port, :get, "/books/2")

    # Validation is still enforced over the wire.
    assert {:ok, %{status: 400}} =
             request(port, :post, "/books", Jason.encode!(%{"author" => "Nobody"}))

    # Unknown book is a 404, not a crash.
    assert {:ok, %{status: 404}} = request(port, :get, "/books/999")
  end

  ## Dependency-free HTTP/1.0 client

  defp free_port do
    {:ok, socket} = :gen_tcp.listen(0, [:binary, active: false])
    {:ok, port} = :inet.port(socket)
    :gen_tcp.close(socket)
    port
  end

  defp request(port, method, path, body \\ nil) do
    case :gen_tcp.connect(~c"127.0.0.1", port, [:binary, active: false], 5_000) do
      {:ok, socket} ->
        try do
          with :ok <- send_request(socket, method, path, body) do
            with {:ok, raw} <- recv_all(socket, "") do
              parse_response(raw)
            end
          end
        after
          :gen_tcp.close(socket)
        end

      {:error, reason} ->
        {:error, reason}
    end
  end

  defp send_request(socket, method, path, body) do
    headers =
      [
        {"host", "localhost"},
        {"connection", "close"},
        {"content-type", "application/json"},
        if(body, do: {"content-length", Integer.to_string(byte_size(body))})
      ]
      |> Enum.reject(&is_nil/1)

    lines = ["#{String.upcase(to_string(method))} #{path} HTTP/1.0"]

    lines =
      Enum.reduce(headers, lines, fn {name, value}, acc -> acc ++ ["#{name}: #{value}"] end)

    # Every line (including the last header) is CRLF-terminated, and a
    # trailing blank CRLF marks the end of the header block.
    head = Enum.map_join(lines, "", &(&1 <> "\r\n"))

    :gen_tcp.send(socket, head <> "\r\n" <> (body || ""))
  end

  defp recv_all(socket, acc) do
    case :gen_tcp.recv(socket, 0, 5_000) do
      {:ok, data} -> recv_all(socket, acc <> data)
      {:error, :closed} -> {:ok, acc}
      {:error, reason} -> {:error, reason}
    end
  end

  defp parse_response(raw) do
    case String.split(raw, "\r\n\r\n", parts: 2) do
      [head, body] ->
        with [status_line | _] <- String.split(head, "\r\n"),
             [_version, code | _] <- String.split(status_line, " ", parts: 3),
             {status, ""} <- Integer.parse(code) do
          {:ok, %{status: status, body: body}}
        else
          _other -> {:error, {:malformed_response, raw}}
        end

      _other ->
        {:error, {:malformed_response, raw}}
    end
  end
end