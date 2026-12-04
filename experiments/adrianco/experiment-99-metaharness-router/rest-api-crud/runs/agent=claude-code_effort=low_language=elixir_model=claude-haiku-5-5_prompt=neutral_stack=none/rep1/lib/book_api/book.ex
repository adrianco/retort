defmodule BookApi.Book do
  @moduledoc """
  Book representation and pure input validation.

  A book is a map with the keys `:title`, `:author`, `:year` and `:isbn`.
  `title` and `author` are required non-blank strings; `year` is an optional
  integer between 0 and 9999; `isbn` is an optional string.
  """

  @fields [:title, :author, :year, :isbn]

  @type t :: %{
          title: String.t(),
          author: String.t(),
          year: integer() | nil,
          isbn: String.t() | nil
        }
  @type errors :: %{atom() => String.t()}

  @doc "Returns an empty book with all fields nil."
  def empty, do: %{title: nil, author: nil, year: nil, isbn: nil}

  @doc """
  Builds a validated book from a params map with string keys (as decoded from JSON).
  Only keys present in `params` are applied on top of `base`.
  """
  @spec apply_params(map(), map()) :: {:ok, t()} | {:error, errors()}
  def apply_params(base, params) when is_map(base) and is_map(params) do
    {book, errors} =
      Enum.reduce(@fields, {base, %{}}, fn field, {acc, errs} ->
        key = Atom.to_string(field)

        case Map.fetch(params, key) do
          :error ->
            {acc, errs}

          {:ok, value} ->
            case cast(field, value) do
              {:ok, v} -> {Map.put(acc, field, v), errs}
              {:error, msg} -> {acc, Map.put(errs, field, msg)}
            end
        end
      end)

    errors =
      Enum.reduce([:title, :author], errors, fn field, errs ->
        if is_nil(Map.get(book, field)) and not Map.has_key?(errs, field),
          do: Map.put(errs, field, "is required"),
          else: errs
      end)

    if map_size(errors) == 0, do: {:ok, book}, else: {:error, errors}
  end

  @doc "Validates a params map for a new book."
  def build(params), do: apply_params(empty(), params)

  defp cast(field, value) when field in [:title, :author] do
    cond do
      is_nil(value) -> {:ok, nil}
      not is_binary(value) -> {:error, "must be a string"}
      String.trim(value) == "" -> {:error, "can't be blank"}
      true -> {:ok, String.trim(value)}
    end
  end

  defp cast(:year, nil), do: {:ok, nil}

  defp cast(:year, value) when is_integer(value) and value >= 0 and value <= 9999,
    do: {:ok, value}

  defp cast(:year, _), do: {:error, "must be an integer between 0 and 9999"}

  defp cast(:isbn, nil), do: {:ok, nil}
  defp cast(:isbn, value) when is_binary(value), do: {:ok, blank_to_nil(String.trim(value))}
  defp cast(:isbn, _), do: {:error, "must be a string"}

  defp blank_to_nil(""), do: nil
  defp blank_to_nil(s), do: s
end
