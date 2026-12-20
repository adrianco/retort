defmodule Books do
  use Application

  def start(_, opts) do
    children =
      if opts[:test] do
        []
      else
        [
          {Books.Store, "books.dets"},
          {Bandit, plug: Books.Router, port: String.to_integer(System.get_env("PORT", "4000"))}
        ]
      end

    Supervisor.start_link(children, strategy: :one_for_one)
  end
end

defmodule Books.Store do
  use GenServer
  def start_link(path), do: GenServer.start_link(__MODULE__, path, name: __MODULE__)

  def init(path) do
    Process.flag(:trap_exit, true)
    {:ok, t} = :dets.open_file(:books, file: String.to_charlist(path))
    :dets.insert_new(t, {:sequence, 0})
    {:ok, t}
  end

  def terminate(_, table), do: :dets.close(table)
  def request(op), do: GenServer.call(__MODULE__, op)

  def handle_call(op, _, table) do
    result = execute(table, op)
    {:reply, result, table}
  end

  defp execute(t, {:list, author}) do
    :dets.foldl(
      fn
        {id, b}, acc
        when is_integer(id) and (is_nil(author) or :erlang.map_get("author", b) == author) ->
          [b | acc]

        _, acc ->
          acc
      end,
      [],
      t
    )
    |> Enum.sort_by(& &1["id"])
  end

  defp execute(t, {:create, attrs}) do
    id = :dets.update_counter(t, :sequence, 1)
    save(t, id, attrs)
  end

  defp execute(t, {action, id}) do
    case :dets.lookup(t, id) do
      [] ->
        :missing

      [{_, book}] ->
        case action do
          :get ->
            book

          :delete ->
            :ok = :dets.delete(t, id)
            :ok = :dets.sync(t)
            book

          {:update, attrs} ->
            save(t, id, Map.merge(book, attrs))
        end
    end
  end

  defp save(t, id, attrs) do
    book = Map.put(attrs, "id", id)
    :ok = :dets.insert(t, {id, book})
    :ok = :dets.sync(t)
    book
  end
end
