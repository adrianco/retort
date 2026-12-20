defmodule Books.Router do
  use Plug.Router
  alias Books.Store
  plug(:match)
  plug(:dispatch)

  get "/health" do
    json(conn, 200, %{status: "ok"})
  end

  get "/books" do
    author = fetch_query_params(conn).query_params["author"]
    json(conn, 200, Store.request({:list, author}))
  end

  post "/books" do
    write(conn, :create)
  end

  get "/books/:id" do
    respond(conn, Store.request({:get, id_number(id)}))
  end

  put "/books/:id" do
    write(conn, id_number(id))
  end

  delete "/books/:id" do
    respond(conn, Store.request({:delete, id_number(id)}))
  end

  match _ do
    respond(conn, :missing)
  end

  defp id_number(id) do
    case Integer.parse(id) do
      {n, ""} when n > 0 -> n
      _ -> -1
    end
  end

  defp write(conn, target) do
    with {:ok, body, conn} <- read_body(conn, length: 1_000_000),
         {:ok, data} when is_map(data) <- JSON.decode(body) do
      attrs = Map.take(data, ~w(title author year isbn))

      cond do
        !valid?(attrs, target) ->
          json(conn, 422, %{
            error: "Expected nonblank title and author, optional integer year and string isbn"
          })

        target == :create ->
          json(conn, 201, Store.request({:create, attrs}))

        true ->
          respond(conn, Store.request({{:update, attrs}, target}))
      end
    else
      {:more, _, conn} -> json(conn, 413, %{error: "Body too large"})
      _ -> json(conn, 400, %{error: "Expected a JSON object"})
    end
  end

  defp valid?(attrs, target) do
    map_size(attrs) > 0 and
      Enum.all?(~w(title author), fn key ->
        case Map.fetch(attrs, key) do
          :error -> target != :create
          {:ok, v} -> is_binary(v) and String.trim(v) != ""
        end
      end) and (is_nil(attrs["year"]) or is_integer(attrs["year"])) and
      (is_nil(attrs["isbn"]) or is_binary(attrs["isbn"]))
  end

  defp respond(conn, :missing), do: json(conn, 404, %{error: "Not found"})
  defp respond(conn, book), do: json(conn, 200, book)

  defp json(conn, status, value),
    do:
      conn |> put_resp_content_type("application/json") |> send_resp(status, JSON.encode!(value))
end
