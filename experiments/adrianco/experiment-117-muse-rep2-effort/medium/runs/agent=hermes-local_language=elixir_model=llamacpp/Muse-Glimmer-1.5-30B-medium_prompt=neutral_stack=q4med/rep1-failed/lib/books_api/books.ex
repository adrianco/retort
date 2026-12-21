defmodule BooksAPI.Books do
  @moduledoc "Validation and CRUD for books, delegating storage to BooksAPI.Repo."

  @default_server BooksAPI.Repo

  alias BooksAPI.Repo

  def create(attrs, server \\ @default_server) when is_map(attrs) do
    with {:ok, fields} <- validate(attrs, :create) do
      Repo.insert(server, fields)
    end
  end

  def list(server \\ @default_server), do: Repo.all(server)

  def list_by_author(author, server \\ @default_server), do: Repo.by_author(server, author)

  def get(id, server \\ @default_server), do: Repo.get(server, id)

  def update(id, attrs, server \\ @default_server) when is_map(attrs) do
    case Repo.get(server, id) do
      :not_found ->
        :not_found

      {:ok, existing} ->
        case validate(attrs, :update, existing) do
          {:ok, fields} -> Repo.update(server, id, fields)
          {:error, _} = err -> err
        end
    end
  end

  def delete(id, server \\ @default_server), do: Repo.delete(server, id)

  # ---- validation ----
  # :create  - title/author required; year/isbn optional (default nil)
  # :update  - title/author required; omitted year/isbn keep stored value,
  #            explicit null clears it.

  defp validate(attrs, kind, existing \\ nil) do
    errors = %{}

    errors =
      errors
      |> check_required(attrs, "title")
      |> check_required(attrs, "author")

    errors =
      errors
      |> check_year(attrs, kind, existing)
      |> check_isbn(attrs, kind, existing)

    if map_size(errors) == 0 do
      year =
        cond do
          Map.has_key?(attrs, "year") -> attrs["year"]
          kind == :update -> existing.year
          true -> nil
        end

      isbn =
        cond do
          Map.has_key?(attrs, "isbn") -> attrs["isbn"]
          kind == :update -> existing.isbn
          true -> nil
        end

      {:ok, %{title: attrs["title"], author: attrs["author"], year: year, isbn: isbn}}
    else
      {:error, errors}
    end
  end

  defp check_required(errors, attrs, field) do
    case Map.get(attrs, field) do
      value when is_binary(value) ->
        if String.trim(value) == "", do: Map.put(errors, field, "#{field} is required"), else: errors

      nil ->
        Map.put(errors, field, "#{field} is required")

      _ ->
        Map.put(errors, field, "#{field} must be a string")
    end
  end

  defp check_year(errors, attrs, _kind, _existing) do
    case Map.fetch(attrs, "year") do
      :error ->
        errors

      {:ok, nil} ->
        errors

      {:ok, year} when is_integer(year) ->
        errors

      {:ok, _} ->
        Map.put(errors, "year", "year must be an integer")
    end
  end

  defp check_isbn(errors, attrs, _kind, _existing) do
    case Map.fetch(attrs, "isbn") do
      :error -> errors
      {:ok, nil} -> errors
      {:ok, isbn} when is_binary(isbn) -> errors
      {:ok, _} -> Map.put(errors, "isbn", "isbn must be a string")
    end
  end
end
