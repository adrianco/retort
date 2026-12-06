defmodule BookApi.ServerTest do
  @moduledoc """
  End-to-end smoke test: boots a real Bandit HTTP server (the same way the
  application does) and exercises the API over actual TCP sockets.
  """

  use ExUnit.Case, async: false

  alias BookApi.StoreCase

  setup do
    StoreCase.start_fresh_store()

    port = free_port()
    {:ok, bandit} = Bandit.start_link(plug: BookApi.Router, port: port)
    # Detach so Bandit's lifecycle isn't tied to this process's link; we tear
    # it down explicitly below.
    Process.unlink(bandit)

    on_exit(fn ->
      # Stop Bandit's supervisor tree gracefully (children terminate with the
      # normal :shutdown reason). The catch guards against the odd exit so
      # cleanup can never fail the test; we unlinked above, so nothing
      # propagates to the test process either.
      if Process.alive?(bandit) do
        try do
          Supervisor.stop(bandit)
        catch
          :exit, _reason -> :ok
        end
      end
    end)

    %{port: port}
  end

  test "the API works end to end over real HTTP", %{port: port} do
    health = http_request(port, "GET", "/health")
    assert health.status == 200
    assert Jason.decode!(health.body) == %{"status" => "ok"}

    created =
      http_request(
        port,
        "POST",
        "/books",
        Jason.encode!(%{title: "Smoke Test", author: "Integration Tester", year: 2026})
      )

    assert created.status == 201
    assert created.headers["location"] == "/books/1"

    book = Jason.decode!(created.body)
    assert book["title"] == "Smoke Test"
    assert book["id"] == 1

    invalid = http_request(port, "POST", "/books", Jason.encode!(%{author: "Nobody"}))
    assert invalid.status == 400

    http_request(
      port,
      "POST",
      "/books",
      Jason.encode!(%{title: "Other", author: "Someone Else"})
    )

    list = http_request(port, "GET", "/books")
    assert list.status == 200
    assert length(Jason.decode!(list.body)) == 2

    filtered = http_request(port, "GET", "/books?author=integration")
    assert Jason.decode!(filtered.body) |> length() == 1

    fetched = http_request(port, "GET", "/books/1")
    assert fetched.status == 200
    assert Jason.decode!(fetched.body)["title"] == "Smoke Test"

    updated = http_request(port, "PUT", "/books/1", Jason.encode!(%{year: 2027}))
    assert updated.status == 200
    assert Jason.decode!(updated.body)["year"] == 2027

    deleted = http_request(port, "DELETE", "/books/1")
    assert deleted.status == 204

    assert http_request(port, "GET", "/books/1").status == 404
  end

  ## HTTP helpers over raw sockets

  defp free_port do
    {:ok, sock} = :gen_tcp.listen(0, [:binary, active: false])
    {:ok, port} = :inet.port(sock)
    :gen_tcp.close(sock)
    port
  end

  defp http_request(port, method, path, body \\ nil) do
    body = body || ""

    content_headers =
      if byte_size(body) > 0 do
        ["content-type: application/json", "content-length: #{byte_size(body)}"]
      else
        []
      end

    request =
      "#{method} #{path} HTTP/1.1\r\n" <>
        "host: localhost\r\n" <>
        "connection: close\r\n" <>
        "accept: */*\r\n" <>
        Enum.map_join(content_headers, "", &(&1 <> "\r\n")) <>
        "\r\n" <> body

    {:ok, sock} =
      :gen_tcp.connect(~c"127.0.0.1", port, [:binary, active: false, packet: :raw], 5_000)

    :ok = :gen_tcp.send(sock, request)
    raw = recv_response(sock, "")
    :gen_tcp.close(sock)

    parse_response(raw)
  end

  defp recv_response(sock, acc) do
    case :gen_tcp.recv(sock, 0, 5_000) do
      {:ok, data} -> recv_response(sock, acc <> data)
      {:error, :closed} -> acc
      {:error, reason} -> flunk("socket error while reading response: #{inspect(reason)}")
    end
  end

  defp parse_response(raw) do
    [head, body] = String.split(raw, "\r\n\r\n", parts: 2)
    [status_line | header_lines] = String.split(head, "\r\n")
    ["HTTP/1.1", status | _rest] = String.split(status_line, " ")

    headers =
      Map.new(header_lines, fn line ->
        [name, value] = String.split(line, ":", parts: 2)
        {String.downcase(String.trim(name)), String.trim(value)}
      end)

    %{status: String.to_integer(status), headers: headers, body: body}
  end
end
