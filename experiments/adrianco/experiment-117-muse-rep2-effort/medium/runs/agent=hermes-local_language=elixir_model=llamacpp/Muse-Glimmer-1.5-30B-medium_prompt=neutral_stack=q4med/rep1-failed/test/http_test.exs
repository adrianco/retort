defmodule BooksAPI.HTTPTest do
  use ExUnit.Case, async: false

  # Raw :gen_tcp client against a real Bandit instance on an ephemeral port.
  # HTTP/1.0 + Connection: close keeps responses unchunked.

  setup do
    {:ok, listen} = :gen_tcp.listen(0, [])
    {:ok, port} = :inet.port(listen)
    :gen_tcp.close(listen)

    start_supervised!(%{id: :http_test, start: {Bandit, :start_link, [[plug: BooksAPI.Router, port: port]]}})
    {:ok, port: port}
  end

  defp request(port, method, path, body \\ nil) do
    headers =
      [
        {"Host", "localhost"},
        {"Connection", "close"}
      ] ++ if(body, do: [{"Content-Type", "application/json"}, {"Content-Length", Integer.to_string(byte_size(body))}], else: [])

    request_line = "#{method} #{path} HTTP/1.0\r\n"
    header_block = Enum.map_join(headers, "", fn {k, v} -> "#{k}: #{v}\r\n" end) <> "\r\n"

    {:ok, socket} = :gen_tcp.connect(~c"localhost", port, [:binary, active: false], 5_000)
    :ok = :gen_tcp.send(socket, request_line <> header_block <> (body || ""))
    {:ok, raw} = :gen_tcp.recv(socket, 0, 5_000)
    :gen_tcp.close(socket)

    [head, resp_body] = String.split(raw, "\r\n\r\n", parts: 2)
    [_version, status | _] = head |> String.split("\r\n") |> hd() |> String.split(" ")
    {String.to_integer(status), resp_body}
  end

  test "end-to-end CRUD over real HTTP", %{port: port} do
    {200, body} = request(port, "GET", "/health")
    assert Jason.decode!(body) == %{"status" => "ok"}

    {201, body} =
      request(port, "POST", "/books", Jason.encode!(%{"title" => "HTTP Dune", "author" => "HTTP Herbert", "year" => 1965}))

    book = Jason.decode!(body)
    assert book["title"] == "HTTP Dune"
    id = book["id"]

    {200, body} = request(port, "GET", "/books?author=http%20herbert")
    assert Enum.any?(Jason.decode!(body), &(&1["id"] == id))

    {200, body} = request(port, "PUT", "/books/#{id}", Jason.encode!(%{"title" => "HTTP Dune 2", "author" => "HTTP Herbert"}))
    assert Jason.decode!(body)["title"] == "HTTP Dune 2"

    {204, ""} = request(port, "DELETE", "/books/#{id}")
    {404, _} = request(port, "GET", "/books/#{id}")
  end
end
