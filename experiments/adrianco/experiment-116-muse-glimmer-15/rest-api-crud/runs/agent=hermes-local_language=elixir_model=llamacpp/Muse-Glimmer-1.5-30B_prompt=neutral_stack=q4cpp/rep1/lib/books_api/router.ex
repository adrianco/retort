defmodule BooksApi.Router do
  @moduledoc false
  use Plug.Router

  alias BooksApi.Books

  plug Plug.Logger
  plug :fetch_params
  plug :match
  plug :dispatch

  defp fetch_params(conn, _opts), do: Plug.Conn.fetch_query_params(conn)

  get "/health" do
    send_json(conn, 200, %{"status" => "ok"})
  end

  get "/books" do
    author = conn.query_params["author"]

    case Books.list_books(author) do
      {:ok, books} -> send_json(conn, 200, books)
      {:error, reason} -> send_json(conn, 500, %{"error" => to_string(reason)})
    end
  end

  post "/books" do
    with {:ok, attrs} <- parse_json(conn) do
      case Books.create_book(attrs) do
        {:ok, book} -> send_json(conn, 201, book)
        {:error, msg} when is_binary(msg) -> send_json(conn, 400, %{"error" => msg})
        {:error, reason} -> send_json(conn, 500, %{"error" => to_string(reason)})
      end
    else
      {:error, conn} -> conn
    end
  end

  get "/books/:id" do
    case parse_id(id) do
      {:ok, int_id} ->
        case Books.get_book(int_id) do
          {:ok, book} -> send_json(conn, 200, book)
          {:error, :not_found} -> send_json(conn, 404, %{"error" => "book not found"})
          {:error, reason} -> send_json(conn, 500, %{"error" => to_string(reason)})
        end

      :error ->
        send_json(conn, 404, %{"error" => "book not found"})
    end
  end

  put "/books/:id" do
    case parse_id(id) do
      {:ok, int_id} ->
        with {:ok, attrs} <- parse_json(conn) do
          case Books.update_book(int_id, attrs) do
            {:ok, book} -> send_json(conn, 200, book)
            {:error, :not_found} -> send_json(conn, 404, %{"error" => "book not found"})
            {:error, msg} when is_binary(msg) -> send_json(conn, 400, %{"error" => msg})
            {:error, reason} -> send_json(conn, 500, %{"error" => to_string(reason)})
          end
        else
          {:error, conn} -> conn
        end

      :error ->
        send_json(conn, 404, %{"error" => "book not found"})
    end
  end

  delete "/books/:id" do
    case parse_id(id) do
      {:ok, int_id} ->
        case Books.delete_book(int_id) do
          :ok -> Plug.Conn.send_resp(conn, 204, "")
          {:error, :not_found} -> send_json(conn, 404, %{"error" => "book not found"})
          {:error, reason} -> send_json(conn, 500, %{"error" => to_string(reason)})
        end

      :error ->
        send_json(conn, 404, %{"error" => "book not found"})
    end
  end

  match _ do
    send_json(conn, 404, %{"error" => "not found"})
  end

  defp parse_id(id) do
    case Integer.parse(id) do
      {n, ""} when n > 0 -> {:ok, n}
      _ -> :error
    end
  end

  defp parse_json(conn) do
    case Plug.Conn.read_body(conn) do
      {:ok, "", _conn} ->
        {:error, json_error(conn, "invalid JSON body")}

      {:ok, body, conn} ->
        case Jason.decode(body) do
          {:ok, attrs} when is_map(attrs) -> {:ok, attrs}
          {:ok, _} -> {:error, json_error(conn, "request body must be a JSON object")}
          {:error, _} -> {:error, json_error(conn, "invalid JSON body")}
        end

      _ ->
        {:error, json_error(conn, "invalid JSON body")}
    end
  end

  defp json_error(conn, msg), do: send_json(conn, 400, %{"error" => msg})

  defp send_json(conn, status, data) do
    conn
    |> Plug.Conn.put_resp_content_type("application/json")
    |> Plug.Conn.send_resp(status, Jason.encode!(data))
  end
end
