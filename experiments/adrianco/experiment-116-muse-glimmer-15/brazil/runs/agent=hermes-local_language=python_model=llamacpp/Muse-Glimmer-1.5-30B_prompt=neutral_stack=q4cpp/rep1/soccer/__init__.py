"""Brazilian Soccer knowledge-graph / query engine (stdlib data layer + MCP server)."""
from .data import SoccerData
from .models import Match, Player

__all__ = ["SoccerData", "Match", "Player"]
__version__ = "1.0.0"
