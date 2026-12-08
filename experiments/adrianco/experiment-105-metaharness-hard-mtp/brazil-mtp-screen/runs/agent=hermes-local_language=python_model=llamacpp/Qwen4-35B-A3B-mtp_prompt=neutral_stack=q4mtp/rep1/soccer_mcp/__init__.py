"""Brazilian Soccer MCP Server package.

An MCP (Model Context Protocol) server providing a knowledge-graph
interface over Brazilian soccer datasets: Brasileirão/Série A, Copa do
Brasil, Copa Libertadores, Série B/C matches and a FIFA player database
(see TASK.md / brazilian-soccer-mcp-guide.md for the specification).

Modules:
- normalization: team-name/date/competition normalisation (the datasets
  use different naming conventions and date formats)
- data_store: CSV loading + in-memory indexes
- knowledge_graph: team/competition/player graph with rivalry edges
- queries: the query engine behind every MCP tool
- nl_query: rule-based natural-language router
- server: MCP tool definitions (MCPServer from the official `mcp` SDK)
"""

from .data_store import SoccerStore, get_store, reset_store
from .server import create_server

__version__ = "1.0.0"

__all__ = ["SoccerStore", "get_store", "reset_store", "create_server",
           "__version__"]