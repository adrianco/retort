# Context: SoccerMcp.Store — GenServer holding the loaded datasets in memory so
# each query is answered from RAM (keeps simple lookups well under the 2 s
# target). Data directory defaults to `data/kaggle` (relative to the working
# directory) and can be overridden with the :data_dir application env or the
# start option of the same name.
# Used by: SoccerMcp.Application, SoccerMcp.Tools (via data/1).

defmodule SoccerMcp.Store do
  @moduledoc "In-memory store of loaded match and player data."

  use GenServer

  alias SoccerMcp.Loader

  @default_dir "data/kaggle"

  def start_link(opts \\ []) do
    GenServer.start_link(__MODULE__, opts, name: Keyword.get(opts, :name, __MODULE__))
  end

  @doc "Returns %{matches: [...], players: [...]}."
  @spec data(GenServer.server()) :: %{matches: [map()], players: [map()]}
  def data(server \\ __MODULE__), do: GenServer.call(server, :data, :infinity)

  @impl true
  def init(opts) do
    case Keyword.fetch(opts, :data) do
      {:ok, data} -> {:ok, data}
      :error -> load(opts)
    end
  end

  defp load(opts) do
    dir = Keyword.get(opts, :data_dir, Application.get_env(:soccer_mcp, :data_dir, @default_dir))

    case Loader.load_dir(dir) do
      {:ok, data} -> {:ok, data}
      {:error, reason} -> {:stop, {:load_failed, reason}}
    end
  end

  @impl true
  def handle_call(:data, _from, data), do: {:reply, data, data}
end
