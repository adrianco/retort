"""Brazilian Soccer MCP Server.

An MCP (Model Context Protocol) server exposing a knowledge-graph style
query interface over Brazilian soccer datasets (Brasileirão, Copa do
Brasil, Copa Libertadores, an extended match-statistics dataset and the
FIFA player database).

Run the stdio server with::

    python -m soccer_mcp [--data-dir DIR] [--check]
"""

__version__ = "1.0.0"

from soccer_mcp.loader import DataStore, Match, Player  # noqa: F401
from soccer_mcp.server import build_server  # noqa: F401

__all__ = ["DataStore", "Match", "Player", "build_server", "__version__"]