# Context: SoccerMcp.Application — OTP application. Starts SoccerMcp.Store,
# which loads the datasets once at boot.
# Used by: mix (mod: in mix.exs). Serving over stdio is done by Mix.Tasks.SoccerMcp.Serve.

defmodule SoccerMcp.Application do
  @moduledoc false
  use Application

  @impl true
  def start(_type, _args) do
    children = [SoccerMcp.Store]
    Supervisor.start_link(children, strategy: :one_for_one, name: SoccerMcp.Supervisor)
  end
end
