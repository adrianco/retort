"""Brazilian Soccer MCP server: knowledge-graph-style queries over Kaggle
match and FIFA player CSVs (see TASK.md). Public surface:

- :class:`brazil_soccer.data.SoccerData` - unified, deduplicated datasets
- ``brazil_soccer.queries`` - match/team/player/competition/statistics queries
- ``brazil_soccer.nl.answer_question`` - natural-language answers
- ``brazil_soccer.server`` - MCP (FastMCP, with stdio JSON-RPC fallback)
"""
from .data import Match, Player, SoccerData

__all__ = ["Match", "Player", "SoccerData"]
__version__ = "1.0.0"
