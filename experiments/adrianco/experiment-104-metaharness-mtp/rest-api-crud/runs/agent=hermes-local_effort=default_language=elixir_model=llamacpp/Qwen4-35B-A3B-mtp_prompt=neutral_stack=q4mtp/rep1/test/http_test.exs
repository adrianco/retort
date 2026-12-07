defmodule BooksAPI.HttpTest do
  @moduledoc """
  End-to-end integration tests: start a real Bandit server on an ephemeral
  port and talk to it over a raw TCP socket using HTTP/1.0 requests
  (Connection: close keeps responses unchunked and trivially parseable —
  no HTTP client dependency needed).
  """

  use ExUnit.Case, async: false

  alias BooksAPI.Repo

  setup do
    Repo.reset()
    port = ephemeral_port()

    start_supervised!(%{
      id: :http,
      start: {Bandit, :start_link, [[plug: BooksAPI.Router, port: port]]}
    })

    %{port: port}
  end

  # Bind port 0 to let the OS pick a free port, then release it.
  defp ephemeral_port do
    {:ok, socket} = :gen_tcp.listen(0, [:binary, active: false])
    {:ok, port} = :inet.port(socket)
    :ok = :gen_tcp.close(socket)
    port
  end

  # --- Minimal HTTP/1.0 client over raw TCP ---

  defp request(port, method, path, body \\ nil) do
    headers =
      [
        {"host", "127.0.0.1:#{port}"},
        {"connection", "close"}
      ] ++
        if body do
          [
            {"content-type", "application/json"},
            {"content-length", Integer.to_string(byte_size(body))}
          ]
        else
          []
        end

    # Each header line is individually CRLF-terminated, followed by one
    # blank CRLF that ends the header block.
    header_blob =
      Enum.map_join(headers, "", fn {name, value} -> "#{name}: #{value}\r\n" end)

    payload = "#{method} #{path} HTTP/1.0\r\n#{header_blob}\r\n#{body || ""}"

    {:ok, socket} =
      :gen_tcp.connect(~c"127.0.0.1", port, [:binary, active: false, packet: :raw], 5_000)

    :ok = :gen_tcp.send(socket, payload)
    raw = recv_all(socket, "")
    :ok = :gen_tcp.close(socket)

    [head, response_body] = String.split(raw, "\r\n\r\n", parts: 2)
    [status_line | _] = String.split(head, "\r\n")
    [_version, status | _rest] = String.split(status_line, " ")

    {String.to_integer(status), response_body}
  end

  defp recv_all(socket, acc) do
    case :gen_tcp.recv(socket, 0, 5_000) do
      {:ok, chunk} -> recv_all(socket, acc <> chunk)
      {:error, :closed} -> acc
    end
  end

  defp json(port, method, path, body \\ nil) do
    {status, response_body} = request(port, method, path, body)
    {status, if(response_body == "", do: nil, else: Jason.decode!(response_body))}
  end

  defp encode(params), do: Jason.encode!(params)

  test "health check over real HTTP", %{port: port} do
    assert {200, %{"status" => "ok"}} = json(port, "GET", "/health")
  end

  test "full book lifecycle over real HTTP", %{port: port} do
    # Create
    created = %{
      "title" => "The Dispossessed",
      "author" => "Ursula K. Le Guin",
      "year" => 1974,
      "isbn" => "978-0060512750"
    }

    assert {201, book} = json(port, "POST", "/books", encode(created))
    assert book["title"] == "The Dispossessed"
    id = book["id"]

    # Create a second book for filtering
    assert {201, _} =
             json(port, "POST", "/books", encode(%{"title" => "Dune", "author" => "Frank Herbert"}))

    # List
    assert {200, books} = json(port, "GET", "/books")
    assert length(books) == 2

    # Filter by author (case-insensitive substring; space URL-encoded)
    assert {200, [filtered]} = json(port, "GET", "/books?author=LE%20GUIN")
    assert filtered["title"] == "The Dispossessed"

    # Get by id
    assert {200, fetched} = json(port, "GET", "/books/#{id}")
    assert fetched["author"] == "Ursula K. Le Guin"

    # Update
    assert {200, updated} = json(port, "PUT", "/books/#{id}", encode(%{"year" => 1975}))
    assert updated["year"] == 1975
    assert updated["title"] == "The Dispossessed"

    # Delete
    assert {204, nil} = json(port, "DELETE", "/books/#{id}")
    assert {404, %{"error" => _}} = json(port, "GET", "/books/#{id}")
  end

  test "validation errors over real HTTP", %{port: port} do
    assert {400, %{"error" => message}} = json(port, "POST", "/books", encode(%{"author" => "X"}))
    assert message =~ "title"

    assert {400, %{"error" => _}} = json(port, "POST", "/books", "not json")
    assert {404, %{"error" => _}} = json(port, "GET", "/books/12345")
  end
end