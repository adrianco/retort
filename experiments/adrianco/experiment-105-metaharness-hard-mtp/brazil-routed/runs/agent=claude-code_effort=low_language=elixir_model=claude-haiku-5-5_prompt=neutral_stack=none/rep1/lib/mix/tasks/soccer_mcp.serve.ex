# Context: `mix soccer_mcp.serve` — starts the application and serves MCP over
# stdio. Logging is disabled so stdout carries only JSON-RPC responses.
# Usage: mix soccer_mcp.serve  (run from the repository root so data/kaggle resolves)
# Used by: MCP clients (e.g. Claude Desktop / Claude Code stdio config).

defmodule Mix.Tasks.SoccerMcp.Serve do
  @moduledoc "Serves the Brazilian soccer MCP server over stdio."
  use Mix.Task

  @shortdoc "Runs the Brazilian soccer MCP server on stdio"

  @impl Mix.Task
  def run(_args) do
    Mix.Task.run("app.start")
    Logger.configure(level: :none)
    SoccerMcp.Server.run()
  end
end
