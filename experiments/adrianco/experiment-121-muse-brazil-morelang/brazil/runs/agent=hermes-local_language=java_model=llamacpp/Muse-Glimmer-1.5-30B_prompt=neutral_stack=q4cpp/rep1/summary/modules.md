# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/main/java/com/brazil/mcp/Main.java | Entry point: loads `data/kaggle` (or `--data-dir`), serves MCP over stdio | `main()` |
| src/main/java/com/brazil/mcp/McpServer.java | JSON-RPC 2.0 MCP server; 10 tool definitions + dispatch | `McpServer`, `serve()`, `handle()` |
| src/main/java/com/brazil/mcp/QueryService.java | Query/aggregation layer over loaded data (matches, standings, stats, players) | `QueryService`, `searchMatches()`, `headToHead()`, `teamStats()`, `standings()`, `aggregate()`, `searchPlayers()` |
| src/main/java/com/brazil/mcp/DataLoader.java | Loads the six Kaggle CSVs, de-duplicates overlapping fixtures | `DataLoader`, `load()`, `SoccerData` |
| src/main/java/com/brazil/mcp/NaturalLanguage.java | Intent routing for `natural_language_query` tool | `NaturalLanguage`, `answer()` |
| src/main/java/com/brazil/mcp/TeamNormalizer.java | Team-name normalization (state suffix, accents, aliases) | `key()`, `display()`, `matches()`, `stripAccents()` |
| src/main/java/com/brazil/mcp/Dates.java | Multi-format date parsing (ISO, Brazilian, with time) | `parseDate()` |
| src/main/java/com/brazil/mcp/CsvParser.java | Streaming CSV reader with header map | `parseRows()`, `Row` |
| src/main/java/com/brazil/mcp/Json.java | Minimal JSON parse/stringify (no external deps) | `parse()`, `stringify()`, `asObject()`, `asString()`, `asInt()` |
| src/main/java/com/brazil/mcp/Match.java | Match record | `Match` (record) |
| src/main/java/com/brazil/mcp/Player.java | Player record | `Player` (record) |
| src/test/java/com/brazil/mcp/QueryServiceTest.java | Query-layer unit tests over fixtures | 9 test functions |
| src/test/java/com/brazil/mcp/McpServerTest.java | MCP protocol tests (initialize, tools/list, tools/call) | 5 test functions |
| src/test/java/com/brazil/mcp/NormalizationTest.java | Name/date/JSON normalization tests | 5 test functions |
| src/test/java/com/brazil/mcp/NaturalLanguageTest.java | 20 natural-language questions over fixtures | 1 test function (20 cases) |
| src/test/java/com/brazil/mcp/RealDataTest.java | Integration tests against the real `data/kaggle` CSVs | 3 test functions |
