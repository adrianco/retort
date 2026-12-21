defmodule BooksAPI.Router do
  use Plug.Router

  plug :match
  plug :dispatch

  alias BooksAPI.Books

  get "/health" do
    send_json(conn, 200, %{"status" => "ok"})
  end

  post "/books" do
    case parse_body(conn) do
      {:ok, _conn, attrs} ->
        case Books.create(attrs) do
          {:ok, book} -> send_json(conn, 201, book)
          {:error, errors} when is_map(errors) -> validation_error(conn, errors)
          {:error, reason} -> send_json(conn, 500, %{"error" => to_string(reason)})
        end

      {:error, _conn} ->
        send_json(conn, 400, %{"error" => "invalid JSON body"})
    end
  end

  get "/books" do
    conn = fetch_query_params(conn)
    author = conn.query_params["author"]

    books =
      if is_binary(author) and author != "" do
        Books.list_by_author(author)
      else
        Books.list()
      end

    send_json(conn, 200, books)
  end

  get "/books/:id" do
    case parse_id(id) do
      {:ok, book_id} ->
        case Books.get(book_id) do
          {:ok, book} -> send_json(conn, 200, book)
          :not_found -> send_json(conn, 404, %{"error" => "book not found"})
        end

      :error ->
        send_json(conn, 404, %{"error" => "book not found"})
    end
  end

  put "/books/:id" do
    case parse_id(id) do
      {:ok, book_id} ->
        case parse_body(conn) do
          {:ok, _conn, attrs} ->
            case Books.update(book_id, attrs) do
              {:ok, book} -> send_json(conn, 200, book)
              :not_found -> send_json(conn, 404, %{"error" => "book not found"})
              {:error, errors} when is_map(errors) -> validation_error(conn, errors)
              {:error, reason} -> send_json(conn, 500, %{"error" => to_string(reason)})
            end

          {:error, _conn} ->
            send_json(conn, 400, %{"error" => "invalid JSON body"})
        end

      :error ->
        send_json(conn, 404, %{"error" => "book not found"})
    end
  end

  delete "/books/:id" do
    case parse_id(id) do
      {:ok, book_id} ->
        case Books.delete(book_id) do
          :ok -> send_resp(conn, 204, "")
          :not_found -> send_json(conn, 404, %{"error" => "book not found"})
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

  defp parse_body(conn) do
    case Plug.Conn.read_body(conn) do
      {:ok, body, conn} ->
        if String.trim(body) == "" do
          {:error, conn}
        else
          case Jason.decode(body) do
            {:ok, attrs} when is_map(attrs) -> {:ok, conn, attrs}
            _ -> {:error, conn}
          end
        end

      _ ->
        {:error, conn}
    end
  end

  defp send_json(conn, status, data) do
    conn
    |> put_resp_content_type("application/json")
    |> send_resp(status, Jason.encode!(data))
  end

  defp validation_error(conn, errors) do
    send_json(conn, 400, %{"error" => "validation failed", "errors" => errors})
  end
end
