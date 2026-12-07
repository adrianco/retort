defmodule BooksAPI.HTTPTest do
  @moduledoc """
  End-to-end tests: boots a real Bandit server on an ephemeral port and
  drives it with a minimal raw-socket HTTP/1.0 client (no test-only
  dependencies, real TCP, real HTTP parsing on the server side).
  """

  use ExUnit.Case, async: false

  alias BooksAPI.Repo

  setup do
    :ok = Repo.reset()

    port = free_port()

    start_supervised!(%{
      id: :http_test_listener,
      start: {Bandit, :start_link, [[plug: BooksAPI.Router, port: port]]}
    })

    %{port: port}
  end

  ## Tests

  test "full CRUD lifecycle over real HTTP", %{port: port} do
    # Health check
    assert {200, %{"status" => "ok"}} = http(:GET, port, "/health")

    # Create
    body =
      Jason.encode!(%{
        "title" => "The Stranger",
        "author" => "Albert Camus",
        "year" => 1942,
        "isbn" => "978-0679720201"
      })

    assert {201, created} = http(:POST, port, "/books", body)
    assert created["title"] == "The Stranger"
    assert created["author"] == "Albert Camus"
    id = created["id"]

    # List
    assert {200, books} = http(:GET, port, "/books")
    assert length(books) == 1

    # Fetch one
    assert {200, fetched} = http(:GET, port, "/books/#{id}")
    assert fetched["isbn"] == "978-0679720201"

    # Update (partial)
    assert {200, updated} = http(:PUT, port, "/books/#{id}", Jason.encode!(%{"year" => 1946}))
    assert updated["year"] == 1946
    assert updated["title"] == "The Stranger"

    # Author filter (case-insensitive substring)
    assert {200, filtered} = http(:GET, port, "/books?author=camus")
    assert length(filtered) == 1

    assert {200, none} = http(:GET, port, "/books?author=nobody")
    assert none == []

    # Delete
    assert {204, ""} = http(:DELETE, port, "/books/#{id}")
    assert {404, %{"error" => _}} = http(:GET, port, "/books/#{id}")
  end

  test "validation errors come back as 400 with a message", %{port: port} do
    assert {400, %{"error" => error}} =
             http(:POST, port, "/books", Jason.encode!(%{"author" => "X"}))

    assert error =~ "title"
  end

  test "malformed JSON comes back as 400", %{port: port} do
    assert {400, %{"error" => error}} = http(:POST, port, "/books", "{oops")
    assert error =~ "JSON"
  end

  test "unknown routes come back as 404", %{port: port} do
    assert {404, %{"error" => _}} = http(:GET, port, "/nope")
  end

  ## Minimal raw HTTP/1.0 client

  defp http(method, port, path, body \\ nil) do
    {:ok, socket} =
      :gen_tcp.connect(~c"127.0.0.1", port, [:binary, active: false, packet: :raw], 5_000)

    :ok = :gen_tcp.send(socket, build_request(method, path, body))
    raw = receive_response(socket, <<>>)
    :ok = :gen_tcp.close(socket)

    parse_response(raw)
  end

  # HTTP/1.0 keeps responses unchunked and terminated by connection close,
  # which keeps this tiny client simple.
  defp build_request(method, path, nil) do
    IO.iodata_to_binary([
      "#{method} #{path} HTTP/1.0\r\n",
      "Host: 127.0.0.1\r\n",
      "Connection: close\r\n",
      "\r\n"
    ])
  end

  defp build_request(method, path, body) do
    IO.iodata_to_binary([
      "#{method} #{path} HTTP/1.0\r\n",
      "Host: 127.0.0.1\r\n",
      "Connection: close\r\n",
      "Content-Type: application/json\r\n",
      "Content-Length: #{byte_size(body)}\r\n",
      "\r\n",
      body
    ])
  end

  defp receive_response(socket, acc) do
    case :gen_tcp.recv(socket, 0, 5_000) do
      {:ok, data} -> receive_response(socket, acc <> data)
      {:error, :closed} -> acc
      {:error, reason} -> raise "HTTP test client failed: #{inspect(reason)}"
    end
  end

  defp parse_response(raw) do
    [head, body] =
      case :binary.split(raw, "\r\n\r\n") do
        [head, body] -> [head, body]
        [head] -> [head, ""]
      end

    [status_line | _] = String.split(head, "\r\n")

    status =
      case Regex.run(~r/^HTTP\/\d\.\d (\d{3})/, status_line) do
        [_, code] -> String.to_integer(code)
        nil -> flunk("malformed HTTP status line: #{inspect(status_line)}")
      end

    json =
      case Jason.decode(body) do
        {:ok, term} -> term
        {:error, _} -> body
      end

    {status, json}
  end

  defp free_port do
    {:ok, socket} = :gen_tcp.listen(0, [:binary, active: false])
    {:ok, port} = :inet.port(socket)
    :ok = :gen_tcp.close(socket)
    port
  end
end
