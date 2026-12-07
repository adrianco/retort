defmodule BookApi.Books.Book do
  @moduledoc "Ecto schema and validation for a book in the collection."
  use Ecto.Schema
  import Ecto.Changeset

  @derive {Jason.Encoder, only: [:id, :title, :author, :year, :isbn]}

  @type t :: %__MODULE__{}

  schema "books" do
    field(:title, :string)
    field(:author, :string)
    field(:year, :integer)
    field(:isbn, :string)

    timestamps()
  end

  @castable [:title, :author, :year, :isbn]
  @isbn_format ~r/\A(\d{9}[\dXx]|\d{13})\z/

  def changeset(book, attrs) do
    book
    |> cast(attrs, @castable)
    |> trim_string(:title)
    |> trim_string(:author)
    |> validate_required([:title, :author], message: "can't be blank")
    |> validate_length(:title, max: 500)
    |> validate_length(:author, max: 255)
    |> validate_number(:year, greater_than_or_equal_to: 0, less_than_or_equal_to: max_year())
    |> normalize_isbn()
    |> validate_isbn()
    |> unique_constraint(:isbn, message: "has already been taken")
  end

  defp max_year, do: Date.utc_today().year + 1

  defp trim_string(changeset, field) do
    update_change(changeset, field, fn
      value when is_binary(value) -> String.trim(value)
      value -> value
    end)
  end

  defp normalize_isbn(changeset) do
    update_change(changeset, :isbn, fn
      isbn when is_binary(isbn) -> isbn |> String.replace(~r/[\s-]/, "") |> String.upcase()
      isbn -> isbn
    end)
  end

  defp validate_isbn(changeset) do
    validate_format(changeset, :isbn, @isbn_format, message: "must be a valid ISBN-10 or ISBN-13")
  end
end
