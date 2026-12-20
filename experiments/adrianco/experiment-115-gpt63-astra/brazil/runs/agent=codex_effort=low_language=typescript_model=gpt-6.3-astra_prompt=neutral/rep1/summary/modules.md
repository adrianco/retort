# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| server.ts | MCP stdio server: JSON-RPC loop, tool registry, argument validation | `tool()`, `call()`, stdin read loop |
| soccer.ts | CSV loading, team/date normalization, match merge, query engine | `team()`, `searchMatches()`, `statistics()`, `searchPlayers()`, `Query` |
| test.ts | node:test suite exercising queries + end-to-end MCP stdio | 7 test functions |
