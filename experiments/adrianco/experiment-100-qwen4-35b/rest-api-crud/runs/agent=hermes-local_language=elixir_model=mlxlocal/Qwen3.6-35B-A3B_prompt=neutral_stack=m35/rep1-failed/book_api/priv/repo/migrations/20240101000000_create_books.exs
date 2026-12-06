defmodule BookApi.Repo.Migrations.CreateBooks do
  use Ecto.Migration

  def change do
    create table(:books) do
      add :title, :string
      add :author, :string
      add :year, :integer
      add :isbn, :string

      add :inserted_at, :utc_datetime
      add :updated_at, :utc_datetime
    end
  end
end
