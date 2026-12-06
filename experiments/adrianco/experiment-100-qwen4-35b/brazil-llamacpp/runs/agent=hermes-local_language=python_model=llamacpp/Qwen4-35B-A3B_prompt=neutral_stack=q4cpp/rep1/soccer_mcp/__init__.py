"""Brazilian Soccer MCP Server package.

A Model Context Protocol (MCP) server exposing a knowledge-graph style
query interface over Brazilian soccer datasets (matches and FIFA players).

Modules:
    normalize   - team-name canonicalisation and multi-format date parsing
    data_store  - loads and indexes the CSV datasets in data/kaggle/
    queries     - the query engine (matches, teams, players, competitions, stats)
    server      - the MCP server definition (MCPServer from the official SDK)
"""

__version__ = "1.0.0"