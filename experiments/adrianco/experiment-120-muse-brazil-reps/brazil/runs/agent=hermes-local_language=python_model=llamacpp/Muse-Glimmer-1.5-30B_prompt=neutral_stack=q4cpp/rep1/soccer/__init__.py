"""Brazilian soccer knowledge-graph / MCP query layer.

Stdlib only. Loads the six Kaggle CSVs in ``data/kaggle/`` into unified
Match/Player records and answers match, team, player, competition and
statistical queries. See soccer/mcp_server.py for the MCP (stdio) transport.
"""
from .store import SoccerStore, get_default_store
from .models import Match, Player

__all__ = ["SoccerStore", "get_default_store", "Match", "Player"]
__version__ = "1.0.0"
