defmodule BooksAPI.TestHelpers do
  @moduledoc """
  Shared helpers for the test suite: isolated database paths, free ports and
  a minimal raw-socket HTTP/1.0 client (keeps the test suite dependency-free
  and avoids chunked-encoding handling entirely).
  """

  @doc "Returns a path for a fresh temporary SQLite database file."
  def unique_db_path do
    Path.join(
      System.tmp_dir!(),
      "books_api_test_#{System.unique_integer([:positive, :monotonic])}.db"
    )
  end

  @doc "Finds a free TCP port by binding port 0 and closing it again."
  def free_port do
    {:ok, socket} = :gen_tcp.listen(0, [])
    {:ok, port} = :inet.port(socket)
    :ok = :gen_tcp.close(socket)
    port
  end

  @doc """
  Performs a raw HTTP/1.0 request over `:gen_tcp` and returns
  `%{status: integer, headers: %{downcased_name => value}, body: binary}`.

  HTTP/1.0 with `Connection: close` keeps responses unchunked and
  connection-terminated, so no chunk decoder is needed.
  """
  def http_request(port, method, path, body \\ nil) do
    method = method |> to_string() |> String.upcase()
    request = build_request(method, path, body)

    case connect_and_send(port, request) do
      {:ok, raw} -> parse_response(raw)
      {:error, reason} -> raise "HTTP request failed: #{inspect(reason)}"
    end
  end

  defp connect_and_send(port, request, attempts \\ 25) do
    case :gen_tcp.connect(~c"127.0.0.1", port, [:binary, active: false], 2000) do
      {:ok, socket} ->
        try do
          :ok = :gen_tcp.send(socket, request)
          recv_all(socket, <<>>)
        after
          :gen_tcp.close(socket)
        end

      {:error, _reason} when attempts > 1 ->
        Process.sleep(20)
        connect_and_send(port, request, attempts - 1)

      {:error, reason} ->
        {:error, reason}
    end
  end

  defp recv_all(socket, acc) do
    case :gen_tcp.recv(socket, 0, 5000) do
      {:ok, data} -> recv_all(socket, acc <> data)
      {:error, :closed} -> {:ok, acc}
      {:error, reason} -> {:error, reason}
    end
  end

  defp build_request(method, path, body) do
    extra =
      if body do
        [
          {"content-type", "application/json"},
          {"content-length", Integer.to_string(byte_size(body))}
        ]
      else
        []
      end

    headers =
      [{"host", "localhost"}, {"connection", "close"}, {"accept", "application/json"}] ++ extra

    # Each header line is CRLF-terminated; the final blank CRLF below ends
    # the header block.
    header_lines =
      Enum.map_join(headers, "", fn {key, value} -> "#{key}: #{value}\r\n" end)

    [
      "#{method} #{path} HTTP/1.0\r\n",
      header_lines,
      "\r\n",
      body || ""
    ]
  end

  defp parse_response(raw) do
    case String.split(raw, "\r\n\r\n", parts: 2) do
      [head, body] ->
        [status_line | header_lines] = String.split(head, "\r\n")

        [_version, status | _rest] = String.split(status_line, " ", parts: 3)

        headers =
          Map.new(header_lines, fn line ->
            case String.split(line, ": ", parts: 2) do
              [key, value] -> {String.downcase(key), value}
              _ -> {String.downcase(line), ""}
            end
          end)

        %{status: String.to_integer(status), headers: headers, body: body}

      _other ->
        %{status: 0, headers: %{}, body: raw}
    end
  end
end
