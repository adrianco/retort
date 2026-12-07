defmodule BookApi.Repo.Migrations.CreateBooks do
  use Ecto.Migration

  def change do
    create table(:books) do
      add :title, :string, null: false
      add :author, :string, null: false
      add :year, :integer
      add :isbn, :string

      timestamps()
    end

    # SQLite treats NULLs as distinct, so books without an ISBN may coexist.
    create unique_index(:books, [:isbn])
  end
end
