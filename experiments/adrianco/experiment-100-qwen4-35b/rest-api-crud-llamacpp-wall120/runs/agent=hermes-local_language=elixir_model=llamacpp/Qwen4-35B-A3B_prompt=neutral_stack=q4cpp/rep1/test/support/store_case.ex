defmodule BookApi.StoreCase do
  @moduledoc """
  Shared test setup: runs each test against a fresh `BookApi.Store` backed by
  a temporary SQLite file, so tests never see each other's data.
  """

  @doc """
  Stops any registered store and starts a fresh one on a unique temp database.

  Registers cleanup (stop the store, delete the database file) with
  `ExUnit.Callbacks.on_exit/1`. Call this from a test module's `setup` block.
  """
  def start_fresh_store do
    stop_store()

    db_path =
      Path.join(System.tmp_dir!(), "book_api_test-#{System.unique_integer([:positive])}.db")

    {:ok, pid} = BookApi.Store.start_link(db_path: db_path)

    ExUnit.Callbacks.on_exit(fn ->
      stop_store()
      File.rm(db_path)
    end)

    pid
  end

  @doc "Stops the registered store process, if any."
  def stop_store do
    case Process.whereis(BookApi.Store) do
      nil -> :ok
      pid -> GenServer.stop(pid)
    end
  end
end
