# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| Soccer.java | MCP stdio server: CSV loaders, in-memory match/player graph, query engine, JSON-RPC dispatch | `main()`, `respond()`, `call()`, `query()`, `players()`, `Match`, `Player`, `Stats` |
| Scenarios.java | Assertion-driven scenario suite exercising the server over the JSON-RPC boundary | `main()`, `when()`, `first()`, `total()` |
| ScenariosTest.java | JUnit wrapper that runs `Scenarios.main` under surefire | `mcpQueries()` |
