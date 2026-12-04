"""Brazilian soccer knowledge base exposed as an MCP (Model Context Protocol) server.

Modules:
- normalize: team-name, competition and date normalisation helpers.
- loaders: CSV readers that turn each provided dataset into Match / Player records.
- dataset: in-memory indexes and query operations over matches and players.
- nl: a small rule-based natural-language front end (``ask``).
- render: plain-text formatting of query results.
- server: stdio JSON-RPC MCP server exposing the queries as tools.
"""

__version__ = "0.1.0"
