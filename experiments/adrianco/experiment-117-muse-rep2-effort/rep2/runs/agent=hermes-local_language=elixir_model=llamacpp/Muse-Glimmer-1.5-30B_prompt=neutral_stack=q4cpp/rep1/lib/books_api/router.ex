defmodule BooksApi.Router do
  use Plug.Router

  alias BooksApi.Books

  plug(:match)
  plug(:dispatch)

  get "/health" do
    send_json(conn, 200, %{"status" => "ok"})
  end

  post "/books" do
    with {:ok, attrs} <- parse_body(conn) do
      case Books.create(attrs) do
        {:ok, book} -> send_json(conn, 201, book)
        {:error, {:validation, message}} -> send_json(conn, 400, %{"error" => message})
        _ -> send_json(conn, 500, %{"error" => "Internal server error"})
      end
    else
      {:error, :invalid_json} -> send_json(conn, 400, %{"error" => "Invalid JSON"})
    end
  end

  get "/books" do
    conn = fetch_query_params(conn)

    case Books.list(conn.query_params["author"]) do
      {:ok, books} -> send_json(conn, 200, books)
      _ -> send_json(conn, 500, %{"error" => "Internal server error"})
    end
  end

  get "/books/:id" do
    case parse_id(id) do
      {:ok, book_id} ->
        case Books.get(book_id) do
          {:ok, book} -> send_json(conn, 200, book)
          {:error, :not_found} -> send_json(conn, 404, %{"error" => "Book not found"})
          _ -> send_json(conn, 500, %{"error" => "Internal server error"})
        end

      :error ->
        send_json(conn, 404, %{"error" => "Book not found"})
    end
  end

  put "/books/:id" do
    with {:ok, attrs} <- parse_body(conn),
         {:ok, book_id} <- parse_id(id) do
      case Books.update(book_id, attrs) do
        {:ok, book} -> send_json(conn, 200, book)
        {:error, :not_found} -> send_json(conn, 404, %{"error" => "Book not found"})
        {:error, {:validation, message}} -> send_json(conn, 400, %{"error" => message})
        _ -> send_json(conn, 500, %{"error" => "Internal server error"})
      end
    else
      {:error, :invalid_json} -> send_json(conn, 400, %{"error" => "Invalid JSON"})
      :error -> send_json(conn, 404, %{"error" => "Book not found"})
    end
  end

  delete "/books/:id" do
    case parse_id(id) do
      {:ok, book_id} ->
        case Books.delete(book_id) do
          :ok -> send_resp(conn, :no_content, "")
          {:error, :not_found} -> send_json(conn, 404, %{"error" => "Book not found"})
          _ -> send_json(conn, 500, %{"error" => "Internal server error"})
        end

      :error ->
        send_json(conn, 404, %{"error" => "Book not found"})
    end
  end

  match _ do
    send_json(conn, 404, %{"error" => "Not found"})
  end

  defp parse_id(id) do
    case Integer.parse(id) do
      {n, ""} when n > 0 -> {:ok, n}
      _ -> :error
    end
  end

  defp parse_body(conn) do
    with {:ok, body, _conn} <- Plug.Conn.read_body(conn),
         {:ok, decoded} <- Jason.decode(body),
         true <- is_map(decoded) do
      {:ok, decoded}
    else
      _ -> {:error, :invalid_json}
    end
  end

  defp send_json(conn, status, data) do
    conn
    |> Plug.Conn.put_resp_content_type("application/json")
    |> Plug.Conn.send_resp(status, Jason.encode!(data))
  end
end
