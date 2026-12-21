defmodule BooksApi.HttpTest do
  use ExUnit.Case, async: false

  setup do
    :ok = BooksApi.Repo.reset()
    :ok = Application.ensure_started(:inets)
    :ok = Application.ensure_started(:ssl)

    {:ok, port} = :gen_tcp.listen(0, [:inet, active: false, packet: :raw])
    {:ok, {_addr, free_port}} = :inet.sockname(port)
    :gen_tcp.close(port)

    start_supervised!(%{
      id: :http_test,
      start: {Bandit, :start_link, [[plug: BooksApi.Router, port: free_port]]}
    })

    wait_until_listening(free_port)

    {:ok, port: free_port}
  end

  defp wait_until_listening(_port, 0), do: raise("Bandit did not start listening")

  defp wait_until_listening(port, attempts) do
    case :gen_tcp.connect(~c"127.0.0.1", port, [:binary, packet: :raw], 200) do
      {:ok, socket} ->
        :gen_tcp.close(socket)
        :ok

      {:error, _} ->
        Process.sleep(100)
        wait_until_listening(port, attempts - 1)
    end
  end

  defp wait_until_listening(port), do: wait_until_listening(port, 50)

  defp request(port, method, path, body \\ nil) do
    url = "http://127.0.0.1:#{port}#{path}"

    headers =
      case body do
        nil -> []
        _ -> [{~c"content-type", ~c"application/json"}]
      end

    http_method = method |> String.downcase() |> String.to_atom()

    result =
      case body do
        nil ->
          :httpc.request(http_method, {url, headers}, [{:timeout, 5000}], body_format: :binary)

        _ ->
          :httpc.request(
            http_method,
            {url, headers, ~c"application/json", body},
            [{:timeout, 5000}], body_format: :binary)
      end

    {:ok, {{_version, status, _reason}, _headers, resp_body}} = result
    {status, resp_body}
  end

  test "end-to-end lifecycle over real HTTP", %{port: port} do
    assert {200, health} = request(port, "GET", "/health")
    assert Jason.decode!(health)["status"] == "ok"

    assert {201, created} =
             request(
               port,
               "POST",
               "/books",
               Jason.encode!(%{
                 "title" => "Dune",
                 "author" => "Frank Herbert",
                 "year" => 1965,
                 "isbn" => "978-0-441-17271-9"
               })
             )

    id = Jason.decode!(created)["id"]

    assert {200, list} = request(port, "GET", "/books")
    assert [%{"id" => ^id}] = Jason.decode!(list)

    assert {200, filtered} = request(port, "GET", "/books?author=FRANK")
    assert [%{"title" => "Dune"}] = Jason.decode!(filtered)

    assert {200, one} = request(port, "GET", "/books/#{id}")
    assert Jason.decode!(one)["author"] == "Frank Herbert"

    assert {200, updated} = request(port, "PUT", "/books/#{id}", Jason.encode!(%{"year" => 1966}))
    assert Jason.decode!(updated)["year"] == 1966
    assert Jason.decode!(updated)["title"] == "Dune"

    assert {204, ""} = request(port, "DELETE", "/books/#{id}")
    assert {404, _} = request(port, "GET", "/books/#{id}")
    assert {400, _} = request(port, "POST", "/books", Jason.encode!(%{"title" => "No Author"}))
  end
end
