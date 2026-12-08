"""Brazilian Soccer MCP Server.

An MCP (Model Context Protocol) server providing a knowledge-graph-style
query interface over Brazilian soccer datasets: Brasileirão, Copa do Brasil,
Copa Libertadores, extended match statistics (BR-Football), historical
Brasileirão (2003-2019) and the FIFA player database.

See TASK.md / brazilian-soccer-mcp-guide.md for the specification.
"""

__version__ = "1.0.0"

from .store import SoccerStore  # noqa: F401
